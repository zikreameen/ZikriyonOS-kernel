//! Zikriyon Kernel — K6: VGA text console (0xB8000, 80x25).
const VGA: *mut u16 = 0xB8000 as *mut u16;
const COLS: usize = 80;
const ROWS: usize = 25;

static mut CUR_X: usize = 0;
static mut CUR_Y: usize = 0;

unsafe fn put_at(x: usize, y: usize, ch: u8, attr: u8) {
    *VGA.add(y * COLS + x) = (attr as u16) << 8 | ch as u16;
}

pub unsafe fn clear() {
    let mut i = 0usize;
    while i < COLS * ROWS {
        *VGA.add(i) = 0x0720;
        i += 1;
    }
    CUR_X = 0;
    CUR_Y = 0;
}

unsafe fn scroll() {
    let mut y = 1usize;
    while y < ROWS {
        let mut x = 0usize;
        while x < COLS {
            *VGA.add((y - 1) * COLS + x) = *VGA.add(y * COLS + x);
            x += 1;
        }
        y += 1;
    }
    let mut x = 0usize;
    while x < COLS {
        *VGA.add((ROWS - 1) * COLS + x) = 0x0720;
        x += 1;
    }
    CUR_Y = ROWS - 1;
}

pub unsafe fn putc(c: u8) {
    if c == b'\n' {
        CUR_X = 0;
        CUR_Y += 1;
        if CUR_Y >= ROWS {
            scroll();
        }
        return;
    }
    if c == b'\r' {
        CUR_X = 0;
        return;
    }
    if c < 0x20 {
        return;
    }
    put_at(CUR_X, CUR_Y, c, 0x07);
    CUR_X += 1;
    if CUR_X >= COLS {
        CUR_X = 0;
        CUR_Y += 1;
        if CUR_Y >= ROWS {
            scroll();
        }
    }
}

pub unsafe fn puts(s: &str) {
    for &b in s.as_bytes() {
        putc(b);
    }
}
