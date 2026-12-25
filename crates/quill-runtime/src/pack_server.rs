use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

static PACK_FILES: OnceLock<RwLock<BTreeMap<String, Vec<u8>>>> = OnceLock::new();
static SERVED_ZIP: OnceLock<Arc<RwLock<Vec<u8>>>> = OnceLock::new();
static SERVER_URL: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn pack_files() -> &'static RwLock<BTreeMap<String, Vec<u8>>> {
    PACK_FILES.get_or_init(|| RwLock::new(BTreeMap::new()))
}

fn served_zip() -> &'static Arc<RwLock<Vec<u8>>> {
    SERVED_ZIP.get_or_init(|| Arc::new(RwLock::new(Vec::new())))
}

fn server_url() -> &'static Mutex<Option<String>> {
    SERVER_URL.get_or_init(|| Mutex::new(None))
}

pub fn pack_add_file(path: &str, data: &[u8]) {
    if let Ok(mut files) = pack_files().write() {
        files.insert(path.trim_start_matches('/').to_string(), data.to_vec());
    }
}

pub fn pack_clear() {
    if let Ok(mut files) = pack_files().write() {
        files.clear();
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn build_stored_zip(entries: &BTreeMap<String, Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        let offset = out.len() as u32;
        out.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
        out.extend_from_slice(&20_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&20_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u16.to_le_bytes());
        central.extend_from_slice(&0_u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out
}

fn sha1_hex(data: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999_u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1_u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC_u32),
                _ => (b ^ c ^ d, 0xCA62_C1D6_u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }
    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

pub fn pack_build_and_serve() -> (String, String) {
    let zip_bytes = if let Ok(files) = pack_files().read() {
        build_stored_zip(&files)
    } else {
        Vec::new()
    };
    let hash = sha1_hex(&zip_bytes);
    if let Ok(mut buf) = served_zip().write() {
        *buf = zip_bytes;
    }

    let env_host = std::env::var("QUILL_PACK_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let env_port = std::env::var("QUILL_PACK_PORT").unwrap_or_else(|_| "0".to_string());
    let public_url = std::env::var("QUILL_PACK_PUBLIC_URL").ok();
    let bind_addr = format!("{env_host}:{env_port}");
    let url = if let Ok(mut guard) = server_url().lock() {
        if let Some(existing) = guard.as_ref() {
            existing.clone()
        } else if let Ok(listener) = TcpListener::bind(&bind_addr) {
            let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
            let url = public_url
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    let host = if env_host == "0.0.0.0" || env_host == "::" {
                        "127.0.0.1".to_string()
                    } else {
                        env_host.clone()
                    };
                    format!("http://{host}:{port}/pack.zip")
                });
            let data_ref = Arc::clone(served_zip());
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let data_ref = Arc::clone(&data_ref);
                    std::thread::spawn(move || {
                        let mut stream = stream;
                        let mut req = [0u8; 1024];
                        let _ = stream.read(&mut req);
                        let body = data_ref.read().map(|b| b.clone()).unwrap_or_default();
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(header.as_bytes());
                        let _ = stream.write_all(&body);
                    });
                }
            });
            *guard = Some(url.clone());
            url
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    (url, hash)
}
