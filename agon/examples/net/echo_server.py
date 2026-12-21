#!/usr/bin/env python3
"""Peers for examples/net, on 127.0.0.1 (the emulated ESP8266 uses the host's network):

  TCP 7777  echoes what it receives
  TCP 7778  sends "bye" and closes
  UDP 7777  echoes each datagram

Run it alongside the emulator:  examples/net/echo_server.py &
"""
import socket
import socketserver
import threading


class Echo(socketserver.BaseRequestHandler):
    def handle(self):
        while data := self.request.recv(4096):
            self.request.sendall(data)


class Bye(socketserver.BaseRequestHandler):
    def handle(self):
        self.request.sendall(b"bye")


class UdpEcho(socketserver.BaseRequestHandler):
    def handle(self):
        data, sock = self.request
        sock.sendto(data, self.client_address)


class Tcp(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


def main():
    servers = [
        Tcp(("127.0.0.1", 7777), Echo),
        Tcp(("127.0.0.1", 7778), Bye),
        socketserver.UDPServer(("127.0.0.1", 7777), UdpEcho),
    ]
    for s in servers[1:]:
        threading.Thread(target=s.serve_forever, daemon=True).start()
    servers[0].serve_forever()


if __name__ == "__main__":
    main()
