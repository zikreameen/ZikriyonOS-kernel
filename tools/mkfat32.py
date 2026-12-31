import struct
SEC = 512
TOTAL = 65536
SPC = 1
RESERVED = 32
NUM_FATS = 2
FAT_SIZE = 512
DATA_START = RESERVED + NUM_FATS * FAT_SIZE

img = bytearray(TOTAL * SEC)
bpb = bytearray(SEC)
bpb[0:3] = b'\xEB\x58\x90'
bpb[3:11] = b'ZIKRIYON'
struct.pack_into('<H', bpb, 0x0B, SEC)
bpb[0x0D] = SPC
struct.pack_into('<H', bpb, 0x0E, RESERVED)
bpb[0x10] = NUM_FATS
struct.pack_into('<H', bpb, 0x11, 0)
struct.pack_into('<H', bpb, 0x13, 0)
bpb[0x15] = 0xF8
struct.pack_into('<H', bpb, 0x16, 0)
struct.pack_into('<I', bpb, 0x20, TOTAL)
struct.pack_into('<I', bpb, 0x24, FAT_SIZE)
struct.pack_into('<I', bpb, 0x2C, 2)
struct.pack_into('<H', bpb, 0x30, 1)
struct.pack_into('<H', bpb, 0x32, 6)
bpb[0x40] = 0x80
bpb[0x42] = 0x29
struct.pack_into('<I', bpb, 0x43, 0x1234ABCD)
bpb[0x47:0x52] = b'ZIKRIYON  '
bpb[0x52:0x5A] = b'FAT32   '
bpb[0x1FE:0x200] = b'\x55\xAA'
img[0:SEC] = bpb

def fat_set(fat_off, cluster, val):
    struct.pack_into('<I', img, fat_off + cluster * 4, val)

for f in range(NUM_FATS):
    off = (RESERVED + f * FAT_SIZE) * SEC
    fat_set(off, 0, 0x0FFFFFF8)
    fat_set(off, 1, 0x0FFFFFFF)
    fat_set(off, 2, 0x0FFFFFFF)   # root dir
    fat_set(off, 3, 0x0FFFFFFF)   # HELLO.TXT

def cluster_off(c):
    return (DATA_START + (c - 2) * SPC) * SEC

# root directory (cluster 2)
def dirent(name, ext, cluster, size, attr=0x20):
    e = bytearray(32)
    e[0:8] = name.ljust(8).encode()
    e[8:11] = ext.ljust(3).encode()
    e[11] = attr
    struct.pack_into('<H', e, 20, cluster >> 16)
    struct.pack_into('<H', e, 26, cluster & 0xFFFF)
    struct.pack_into('<I', e, 28, size)
    return e

root = cluster_off(2)
img[root:root+32] = dirent('ZIKRIYON', 'OS', 0, 0, 0x08)   # volume label
img[root+32:root+64] = dirent('HELLO', 'TXT', 3, 13)
img[cluster_off(3):cluster_off(3)+13] = b'hello zikriyon'
try:
    hb = open('build/hello.bin', 'rb').read()
except FileNotFoundError:
    hb = b''
if hb:
    img[root+64:root+96] = dirent('HELLO', 'BIN', 4, len(hb))
    for f in range(NUM_FATS):
        off = (RESERVED + f * FAT_SIZE) * SEC
        fat_set(off, 4, 0x0FFFFFFF)
    img[cluster_off(4):cluster_off(4)+len(hb)] = hb
try:
    ef = open('build/hello.elf', 'rb').read()
except FileNotFoundError:
    ef = b''
if ef:
    start = 16
    ncl = (len(ef) + SEC - 1) // SEC
    img[root+96:root+128] = dirent('HELLO', 'ELF', start, len(ef))
    for f in range(NUM_FATS):
        off = (RESERVED + f * FAT_SIZE) * SEC
        for i in range(ncl):
            fat_set(off, start + i, 0x0FFFFFFF if i == ncl - 1 else start + i + 1)
    for i in range(ncl):
        img[cluster_off(start + i):cluster_off(start + i) + SEC] = ef[i*SEC:(i+1)*SEC].ljust(SEC, b'\x00')
if len(img) % SEC: img += b'\x00' * (SEC - len(img) % SEC)
open('build/fat32.img', 'wb').write(img)
print('fat32.img written:', len(img), 'bytes, data_start sector', DATA_START)

try:
    sh = open('build/ziksh.elf', 'rb').read()
except FileNotFoundError:
    sh = b''
if sh:
    start = 48
    ncl = (len(sh) + SEC - 1) // SEC
    img[root+128:root+160] = dirent('ZIKSH', 'ELF', start, len(sh))
    for f in range(NUM_FATS):
        off = (RESERVED + f * FAT_SIZE) * SEC
        for i in range(ncl):
            fat_set(off, start + i, 0x0FFFFFFF if i == ncl - 1 else start + i + 1)
    for i in range(ncl):
        img[cluster_off(start + i):cluster_off(start + i) + SEC] = sh[i*SEC:(i+1)*SEC].ljust(SEC, b'\x00')
open('build/fat32.img', 'wb').write(img)
