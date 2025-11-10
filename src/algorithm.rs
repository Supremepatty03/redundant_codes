use std::env;
use std::fs::File; 
use std::io::{self, BufReader, Read, Write}; 
use std::path::PathBuf;

pub struct Crc13 {
    poly : u16,
    width : u8,
    mask : u16,
    topbit : u16,
    state: u16,
    init: u16,
    xor_out: u16,
}

impl Crc13 {
    pub fn new(poly: u16, init: u16, xor_out: u16) -> Self{
        let width = 13u8;
        let mask = ((1u32<<width) - 1) as u16; // маска (0x1FFF /=/ 8191) обеспечивает обнуление битов старше 13-го
        let topbit = 1u16 << (width - 1); // 4096 (0x1000) для проверки старшего бита при сдвигах
        Crc13 {poly, width, mask, topbit, state: init, init, xor_out}
    }

    pub fn reset (&mut self) { self.state = self.init}

    pub fn update_byte(&mut self, byte: u8) {
        for i in 0..8 {
            let bit = ((byte>>(7-i)) & 1) as u16;
            let top = (self.state & self.topbit) !=0;
            self.state = ((self.state << 1) | bit) & self.mask; // сдвиг регистра + входной бит
            if top { self.state ^= self.poly; }

        }
    }
    pub fn finalize (&mut self) -> u16 {
        (self.state ^ self.xor_out) & self.mask
    }
    
    pub fn compute_bytes(bytes: &[u8]) -> u16{
        let mut crc = Crc13::new(0x1CF5, 0x0000, 0x0000);
        for &byte in bytes {crc.update_byte(byte);}
        crc.finalize()
    }
}
pub fn parity_bit(b: u8) -> u8 { // вычисления паритета для одного байта
    (b.count_ones() & 1) as u8 // берём остаток по 2
}
    
pub fn process_file (path : &std::path::Path) -> io::Result<()> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    
    let mut buf = [0u8; 8192];

    let mut packed_parity: Vec<u8> = Vec::new(); // байты паритета
    let mut current_byte : u8 = 0;
    let mut current_bits: u8 = 0; // бит уже записано в current_byte (0..7)

    let mut block_pairs: Vec<u8> = Vec::new(); //  пары (row_parity, col_parity) по блокам
    let mut block_buf = [0u8; 8]; // временный буфер для блока из 8 байт
    let mut block_idx: usize = 0; // индекс текущей позиции в block_buf

    let mut crc = Crc13::new(0x1CF5, 0x0000, 0x0000);

    let mut total_bytes : u64 = 0;

    loop {
        let n = reader.read(&mut buf)?; // n - считано байт
        if n==0 {break;} 

        for &b in &buf[..n] {
            let p = parity_bit(b);
            current_byte = (current_byte << 1) | (p&1);
            current_bits+=1;

            if current_bits == 8{
                packed_parity.push(current_byte);
                current_byte=0;
                current_bits=0;
            }   

            block_buf[block_idx] = b;
            block_idx+=1;
            if block_idx==8 {
                let mut row_parity : u8 = 0;
                for i in 0..8 {row_parity = (row_parity << 1) | (parity_bit(block_buf[i]) & 1);}
                let mut col_parity: u8 = 0;
                for bit_pos in (0..8).rev() {
                    let mut ones = 0u8; // счётчик единиц в столбце
                    for i in 0..8 { ones += (block_buf[i] >> bit_pos) & 1; } // считаем единицы в этом столбце
                    col_parity = (col_parity << 1) | (ones & 1); // добавляем бит паритета столбца
                }
                block_pairs.push(row_parity);
                block_pairs.push(col_parity);
                block_idx = 0;
            }
            crc.update_byte(b);
            total_bytes+=1;
        }
    }
    let crc_value = crc.finalize();

    if current_bits != 0 { // если в конце остались неполные упакованные биты паритета
        let shift = 8 - current_bits; // на сколько нужно сдвинуть, чтобы заполнить байт
        current_byte <<= shift;
        packed_parity.push(current_byte);
    }
    
    if block_idx != 0 {
        for i in block_idx..8 {
            block_buf[i] = 0;
        }
        let mut row_parity: u8 = 0;
        for i in 0..8 {
            row_parity = (row_parity << 1) | (parity_bit(block_buf[i]) & 1); 
        }
        let mut col_parity: u8 = 0;
        for bitpos in (0..8).rev() {
            let mut ones = 0u8;
            for i in 0..8 {ones += (block_buf[i] >> bitpos) & 1;}
            col_parity = (col_parity << 1) | ones & 1;

        }
        block_pairs.push(row_parity);
        block_pairs.push(col_parity);
    }
    let mut out_path = PathBuf::from(path);
    out_path.set_extension("ccs");
    let mut out_File = File::create(&out_path)?;
    
    writeln!(out_File, "Checksum file")?;
    writeln!(out_File, "File: {}", path.display())?;
    writeln!(out_File, "Size: {}", total_bytes)?;

    writeln!(out_File, "crc:")?;
    writeln!(out_File, "  name: CRC-13-BBC")?;
    writeln!(out_File, "  poly: 0x{:X}", 0x1CF5)?;
    writeln!(out_File, "  width: {}", 13)?; 
    writeln!(out_File, "  init: 0x{:X}", 0x0000)?;
    writeln!(out_File, "  xor_out: 0x{:X}", 0x0000)?;
    writeln!(out_File, "  value: 0x{:04X}", crc_value)?; 
    writeln!(out_File)?;

    writeln!(out_File, "parity_per_byte_hex:")?;
    for (i, &b) in packed_parity.iter().enumerate() { // упакованные байты в hex строку
        write!(out_File, "{:02X}", b)?; // один байт в шестнадцатеричном виде
        if (i + 1) % 32 == 0 { writeln!(out_File)?; }
    }
    writeln!(out_File, "\n")?;

    writeln!(out_File, "block_parity_hex (row,col pairs):")?;
    for (i, &b) in block_pairs.iter().enumerate() { // пары в hex-последовательности
        write!(out_File, "{:02X}", b)?;
        if (i + 1) % 32 == 0 { writeln!(out_File)?; }
    }
    writeln!(out_File, "\n")?;

    writeln!(out_File, "# End of .ccs")?;
    println!("Wrote checksums to {}", out_path.display());
    Ok(())
}

pub fn print_usage(program_name: &str) {
    eprintln!("Usage: {} <file>", program_name);
    eprintln!("Example: cargo run --realease -- ./data.bin");
}

