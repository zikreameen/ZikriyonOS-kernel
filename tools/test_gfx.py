import os, socket, subprocess, time
mon = '/tmp/zik-g.sock'; ppm = '/tmp/zik-g.ppm'
for f in (mon, ppm):
    if os.path.exists(f): os.unlink(f)
p = subprocess.Popen(['qemu-system-x86_64', '-drive', 'file=build/zikriyon.img,format=raw,if=ide,index=0',
                      '-drive', 'file=build/fat32.img,format=raw,if=ide,index=1', '-m', '128M',
                      '-display', 'none', '-serial', 'file:/tmp/zik-ser.log', '-no-reboot',
                      '-monitor', f'unix:{mon},server,nowait'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(5)
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); s.connect(mon); time.sleep(0.4)
s.sendall(f'screendump {ppm}\n'.encode()); time.sleep(1.5)
p.terminate()
d = open(ppm,'rb').read()
hdr = d.split(b'\n',3)
print('ppm header:', hdr[0], hdr[1], hdr[2])
w, h = map(int, hdr[1].split())
px = hdr[3]
def at(x,y):
    o = (y*w+x)*3
    return px[o], px[o+1], px[o+2]
print('size', w, h, 'top', at(500,20), 'body', at(500,300))
try:
    log=open('/tmp/zik-ser.log','rb').read().decode('utf-8','replace')
    print('serial vbe:', [l for l in log.replace('\r','').split('\n') if 'vbe:' in l][:2])
except Exception as e: print(e)
