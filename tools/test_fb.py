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
s.sendall(f'screendump {ppm}\n'.encode()); time.sleep(1.5)
p.terminate()
data = open(ppm, 'rb').read()
# P6 header -> find pixel data
idx = 0
for _ in range(3):
    idx = data.index(b'\n', idx) + 1
px = data[idx:]
nonbg = sum(1 for i in range(0, len(px), 3) if px[i] > 100 or px[i+1] > 100)
print('screendump bytes:', len(px), 'bright pixels:', nonbg)
print('FB OK' if nonbg > 200 else 'FB EMPTY')
