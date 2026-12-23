# HTTPS for curl: research notes

Goal: HTTPS in `agon/examples/curl`, with no certificate checking.

## Options

### 1. TLS on the ESP8266 (preferred)

The AT firmware does TLS itself: `AT+CIPSTART=<link>,"SSL","host",443` opens a TLS link,
and data goes over the UART in plaintext, the same as `"TCP"`. In `agon::net` this would be
a `tls_connect` that is a copy of `tcp_connect` (`src/net/mod.rs`, ~line 280) passing
`"SSL"` to `start()`. The eZ80 does no crypto.

### 2. TLS on the eZ80 (fallback; a project in its own right)

- Cost is the key exchange: X25519/P-256 is about 255 steps × ~10 multiplications of
  256-bit numbers. With the 8×8 `MLT`, that's tens of millions of cycles, a few seconds
  at 18 MHz if the inner loops are hand-written in assembly, and much slower through rustc's
  emulated `u64`/`u128`. Skipping certificate checks avoids RSA/ECDSA verification and
  X.509 parsing.
- Bulk cipher (ChaCha20-Poly1305 / AES-GCM): a few KB/s up to maybe tens of KB/s.
- Needs a receive buffer for a full 16 KB record (servers often ignore max_fragment_length).
- `embedded-tls` (no_std, TLS 1.3, can skip verification) pulls in RustCrypto crates with
  64-bit limbs, which are likely large and slow on the 24-bit target. Expect to write your
  own field arithmetic in assembly.

## ESP8266 firmware findings

The driver uses passive receive mode (`AT+CIPRECVMODE=1`, `src/net/mod.rs` ~line 205)
and `AT+CIPMUX=1`, so whether passive mode works over SSL is what matters.

| | NONOS AT 1.x (usually 1.7.x; what most ESP-01s ship with) | ESP-AT 2.x for ESP8266 (RTOS-based; Espressif's recommendation) | ESP_ATMod (third-party) |
|---|---|---|---|
| SSL client via `CIPSTART` | yes | yes (`"SSL"`, `"SSLv6"`) | yes, TLS 1.2 |
| Passive receive over SSL | **no**: "for normal TCP transmission only, and cannot be used on SSL, UDP or WiFi-UART passthrough mode" (manual); maintainer confirmed in NONOS SDK issue #81 (TCP and SSL use separate internal paths) | treated as working: docs mention TCP/SSL together for passive mode | yes: "works in SSL mode in the same way as in TCP mode" |
| SSL links at once | 1 | 1 ("due to limited memory") | several, with smaller buffers |
| Buffer | `AT+CIPSSLSIZE` 2048–4096 | no `CIPSSLSIZE` | `AT+CIPSSLSIZE` 512–4096 |
| Cert checking | off unless enabled | `AT+CIPSSLCCONF` per link; auth_mode 0 means none. Default not confirmed in the docs, so set it explicitly | off by default |

Other notes:
- Both Espressif manuals warn TLS uses a lot of memory, and running out "may cause the
  system reboot". Sites with large certificate chains may fail.
- ESP-AT 2.x: `AT+CIPRECVLEN` returns the *encrypted* length for SSL links, which is larger
  than the data you'll actually read. Don't use it to size reads exactly.
- NONOS 1.x: SSL data always arrives as unsolicited `+IPD,<link>,<len>:<data>`. Supporting
  it means buffering that per link (up to 4 KB per TLS record) with no flow control. Not
  confirmed whether NONOS can mix receive modes per link.
- The emulator's ESP8266 stand-in would also need to support `"SSL"` (e.g. wrap the host
  socket with rustls/native-tls).

## Status (2026-12-21)

Steps 3 and 4 below are done and work in the emulator (curl fetches example.com,
rust-lang.org and badssl.com's expired and self-signed hosts over HTTPS; `examples/net`
still passes). Not yet tried on a real module:
- agon-rs: `Esp8266::tls_connect` sends `AT+CIPSSLSIZE=4096`, `AT+CIPSSLCCONF=<link>,0`
  and `AT+CIPSSLCSNI=<link>,"host"` (errors ignored), then `CIPSTART` with `"SSL"`. If the
  firmware pushes `+IPD` data for a TLS link (NONOS), `read` fails with `Unsupported`.
- curl: `https://`, port 443 by default, and `-v` to print `AT+GMR`.
- fab-agon-emulator: `"SSL"` links through rustls (ring, no certificate checks) with
  passive mode, and the `CIPSSL*` setup commands accepted. Tested live against example.com.
  Since then TLS has been disabled in the emulator (a product decision): it is behind the
  `esp8266-tls` feature, off by default, so `CIPSTART "SSL"` fails in normal builds and
  HTTPS can only be tried on a real module.

## Next steps

1. Find out which firmware the module has: send `AT+GMR` with `Net::command`
   (1.x means NONOS, 2.x means ESP-AT).
2. If NONOS: reflash the ESP-01 with ESP-AT 2.x or ESP_ATMod (both fit a 1 MB ESP-01),
   rather than writing an active-mode path in the driver.
3. Add `Net::tls_connect` (`"SSL"`), sending `AT+CIPSSLCCONF=<link>,0` first on ESP-AT 2.x.
4. In curl, accept `https://` URLs, default to port 443, and use `tls_connect`.
5. Test against a few real HTTPS sites, including some with large certificate chains.

## Sources

- ESP8266 Non-OS AT Instruction Set v3.0.5:
  https://aithinker-static.oss-cn-shenzhen.aliyuncs.com/docs/Public%20Document%20Center/WiFi/esp8266/Support/4a-esp8266_at_instruction_set_en.pdf
- ESP8266 AT Instruction Set v3.0.3: https://navody.dratek.cz/docs/texty/0/309/sada_at_prikazu.pdf
- ESP8266 AT Instruction Set v3.0.1: https://cdn.sparkfun.com/assets/5/1/e/e/5/Spec-16031.pdf
- NONOS SDK issue #81: https://github.com/espressif/ESP8266_NONOS_SDK/issues/81
- ESP-AT v2.2.0.0 (ESP8266) TCP/IP commands:
  https://docs.espressif.com/projects/esp-at/en/release-v2.2.0.0_esp8266/AT_Command_Set/TCP-IP_AT_Commands.html
- ESP-AT v2.1.0.0 (ESP8266) TCP/IP commands:
  https://github.com/espressif/esp-at/blob/release/v2.1.0.0_esp8266/docs/en/AT_Command_Set/TCP-IP_AT_Commands.md
- ESP-AT command set comparison:
  https://docs.espressif.com/projects/esp-at/en/release-v2.2.0.0_esp8266/AT_Command_Set/AT_Command_Set_Comparison.html
- ESP_ATMod: https://github.com/JiriBilek/ESP_ATMod
