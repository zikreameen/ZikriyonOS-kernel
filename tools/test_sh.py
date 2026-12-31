import os, socket, subprocess, time
img = 'build/zikriyon.img'; fat = 'build/fat32.img'; mon = '/tmp/zik-sh.sock'
if os.path.exists(mon): os.unlink(mon)
p = subprocess.Popen(['qemu-system-x86_64', '-drive', f'file={img},format=raw,if=ide,index=0',
                      '-drive', f'file={fat},format=raw,if=ide,index=1', '-m', '128M',
                      '-display', 'none', '-serial', 'stdio', '-no-reboot',
                      '-monitor', f'unix:{mon},server,nowait'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
time.sleep(5)
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); s.connect(mon); time.sleep(0.4)
for k in ['h','e','l','p','ret']:
    s.sendall(f'sendkey {k}\n'.encode()); time.sleep(0.15)
time.sleep(1.5)
p.terminate()
out = p.stdout.read().decode('utf-8','replace').replace('\r','')
lines = [l for l in out.split('\n') if 'zik-sh' in l]
print('\n'.join(lines[-4:]))
