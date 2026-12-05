//! z80trace <prog.bin> [trace] [max-instructions] [entry]
//!
//! Loads a Z80-mode MOS executable at 0x040000 and calls it the way MOS does
//! (CALL.IS from ADL mode with MBASE = 0x04). RST 10h/18h output is printed to
//! stderr; with `trace`, every instruction and the registers go to stdout.
//! ADL-mode (header byte 0x44 = 1) programs are called with a plain CALL from
//! ADL mode, as MOS does (their startup code returns with RET); `entry` (hex
//! address) calls that instead of the load address, e.g. `_main` to skip the
//! startup code.
use ez80::*;

struct Mem(Vec<u8>);
impl Machine for Mem {
    fn peek(&self, a: u32) -> u8 { self.0[(a & 0xFF_FFFF) as usize] }
    fn poke(&mut self, a: u32, v: u8) { self.0[(a & 0xFF_FFFF) as usize] = v }
    fn use_cycles(&self, _c: i32) {}
    fn port_in(&mut self, _a: u16) -> u8 { 0 }
    fn port_out(&mut self, _a: u16, _v: u8) {}
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bin = std::fs::read(&args[1]).expect("read binary");
    let trace = args.get(2).map(|s| s == "trace").unwrap_or(false);
    let max: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(50_000_000);
    let entry = args.get(4).map(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).expect("entry: hex address"));

    let mut m = Mem(vec![0; 1 << 24]);
    m.0[0x40000..0x40000 + bin.len()].copy_from_slice(&bin);
    // RST stubs return with RET.LIL, like MOS's handlers.
    for &v in &[0x08u32, 0x10, 0x18] { m.0[v as usize] = 0x5B; m.0[v as usize + 1] = 0xC9; }
    // MOS header byte 0x44: 0 = Z80 mode, 1 = ADL mode.
    let adl = bin.get(0x44) == Some(&1);
    // Caller: CALL.IS 0x0000 (Z80 mode) or CALL 0x040000 (ADL); then a marker to stop at.
    let caller = 0x0B_0000usize;
    let e = entry.unwrap_or(0x04_0000).to_le_bytes();
    let call: &[u8] = if adl { &[0xCD, e[0], e[1], e[2]] } else { &[0x49, 0xCD, 0x00, 0x00] };
    m.0[caller..caller + call.len()].copy_from_slice(call);
    let done = (caller + call.len()) as u32;

    let mut cpu = Cpu::new_ez80();
    cpu.state.reg.adl = true;
    cpu.state.reg.mbase = 0x04;
    cpu.state.reg.set24(Reg16::SP, 0x0B_FFF0);
    cpu.state.set_pc(caller as u32);
    cpu.set_trace(trace);

    let mut out = String::new();
    for n in 0..max {
        let pc = cpu.state.pc();
        if pc == done {
            eprintln!("{out}\n[returned to MOS: HL={} after {n} instructions]", cpu.state.reg.get24(Reg16::HL));
            return;
        }
        if pc == 0x10 {
            out.push(cpu.state.reg.get8(Reg8::A) as char);
        } else if pc == 0x18 {
            let hl = if adl { cpu.state.reg.get24(Reg16::HL) } else { cpu.state.reg.get16_mbase(Reg16::HL) };
            let len = cpu.state.reg.get16(Reg16::BC) as u32;
            for i in 0..len { out.push(m.peek(hl + i) as char); }
        } else if pc == 0x08 {
            out.push_str(&format!("[mos call A={}]", cpu.state.reg.get8(Reg8::A)));
        }
        cpu.execute_instruction(&mut m);
    }
    eprintln!("{out}\n[stopped after {max} instructions, PC={:06x}]", cpu.state.pc());
}
