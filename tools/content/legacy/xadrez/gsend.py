"""Send JSON commands to the Gambito daemon socket and print each reply (truncated).

Uso: python3 -I Ferramentas/xadrez/gsend.py [SOCKET] '{"cmd":...}' ...   (SOCKET default: $XDG_RUNTIME_DIR/gambito/socket)
"""
import json, os, socket, sys
args = sys.argv[1:]
sock = args.pop(0) if args and not args[0].startswith("{") else os.path.join(os.environ["XDG_RUNTIME_DIR"], "gambito/socket")
s = socket.socket(socket.AF_UNIX); s.connect(sock); f = s.makefile("rw")
for i, raw in enumerate(args):
    req = json.loads(raw); req["request_id"] = str(i); f.write(json.dumps(req) + "\n"); f.flush()
    while True:
        msg = json.loads(f.readline())
        if msg.get("type") == "reply" and msg.get("request_id") == str(i):
            print(json.dumps(msg, ensure_ascii=False)[:500]); break
