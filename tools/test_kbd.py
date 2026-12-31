import os, socket, subprocess, sys, time

img = os.path.join(os.path.dirname(__file__), '..', 'build', 'zikriyon.img')
mon = '/tmp/zik-mon.sock'
if os.path.exists(mon): os.unlink(mon)
p = subprocess.Popen(['qemu-system-x86_64', '-drive', f'file={img},format=raw,if=ide', '-m', '128M',
                      '-nographic', '-no-reboot', '-monitor', f'unix:{mon},server,nowait'],
                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
time.sleep(4)
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(mon)
time.sleep(0.5)
s.sendall(b'sendkey h\n'); time.sleep(0.2)
s.sendall(b'sendkey i\n'); time.sleep(0.2)
s.sendall(b'sendkey spc\n'); time.sleep(0.2)
s.sendall(b'sendkey z\n'); time.sleep(0.2)
s.sendall(b'sendkey i\n'); time.sleep(0.5)
time.sleep(1)
p.terminate()
out = p.stdout.read().decode('utf-8', 'replace')
print(out.replace('\r','')[-600:])
