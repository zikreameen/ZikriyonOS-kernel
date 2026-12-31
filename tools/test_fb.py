import os, socket, subprocess, time

img = os.path.join(os.path.dirname(__file__), '..', 'build', 'zikriyon.img')
mon = '/tmp/zik-fb.sock'
ppm = '/tmp/zik-fb.ppm'
for f in (mon, ppm):
    if os.path.exists(f): os.unlink(f)
p = subprocess.Popen(['qemu-system-x86_64', '-drive', f'file={img},format=raw,if=ide', '-m', '128M',
                      '-display', 'none', '-serial', 'none', '-monitor', f'unix:{mon},server,nowait'],
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(4)
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); s.connect(mon); time.sleep(0.4)
s.sendall(f'screendump {ppm}\n'.encode()); time.sleep(1.0)
s.sendall(b'xp /8xb 0xFD000000\n'); time.sleep(1.0)
print('mon:', s.recv(4096).decode('utf-8','replace')[-200:])
p.terminate()
data = open(ppm, 'rb').read()
# P6 header -> find pixel data
idx = 0
for _ in range(3):
    idx = data.index(b'\n', idx) + 1
px = data[idx:]
nonbg = sum(1 for i in range(0, len(px), 3) if px[i] > 100 or px[i+1] > 100)
print('screendump bytes:', len(px), 'bright pixels:', nonbg)
# check a pixel in the top band and body (1024x768 PPM)
try:
    w = int(data.split(b'\n')[1].split()[0])
    def px_at(x, y):
        o = (y * w + x) * 3
        return px[o], px[o+1], px[o+2]
    print('top band px:', px_at(500, 20), 'body px:', px_at(500, 300))
except Exception as e:
    print('px check err', e)
print('FB OK' if nonbg > 200 else 'FB EMPTY')
