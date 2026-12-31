import os, socket, subprocess, time

img = os.path.join(os.path.dirname(__file__), '..', 'build', 'zikriyon.img')
mon = '/tmp/zik-m.sock'
if os.path.exists(mon): os.unlink(mon)
p = subprocess.Popen(['qemu-system-x86_64', '-drive', f'file={img},format=raw,if=ide', '-m', '128M',
                      '-display', 'none', '-serial', 'stdio', '-no-reboot', '-monitor', f'unix:{mon},server,nowait'],
                     stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
time.sleep(4)
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); s.connect(mon); time.sleep(0.4)
for _ in range(3):
    s.sendall(b'mouse_move 40 20\n'); time.sleep(0.3)
time.sleep(1)
p.terminate()
out = p.stdout.read().decode('utf-8', 'replace').replace('\r', '')
lines = [l for l in out.split('\n') if '0x' in l and ',' in l]
print('mouse lines:', len(lines))
print('\n'.join(lines[-3:]) if lines else 'no mouse events')
