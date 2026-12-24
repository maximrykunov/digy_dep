use sha2::{Digest, Sha256};

pub fn normalize_address(adapter: &str, address: &str) -> String {
    let address = address.trim();
    match adapter {
        "ethereum" => normalize_eth(address),
        "tron" => normalize_tron(address),
        _ => address.to_string(),
    }
}

fn normalize_eth(address: &str) -> String {
    let hex = address.trim_start_matches("0x").trim_start_matches("0X");
    format!("0x{}", hex.to_ascii_lowercase())
}

fn normalize_tron(address: &str) -> String {
    if address.starts_with('T') {
        return address.to_string();
    }

    let hex = address.trim_start_matches("0x").trim_start_matches("0X");
    let hex = if hex.len() == 40 {
        format!("41{hex}")
    } else {
        hex.to_ascii_lowercase()
    };

    hex_to_tron_base58(&hex).unwrap_or_else(|| address.to_string())
}

fn hex_to_tron_base58(hex: &str) -> Option<String> {
    let payload = decode_hex(hex)?;
    if payload.len() != 21 {
        return None;
    }

    let first = Sha256::digest(&payload);
    let second = Sha256::digest(first);
    let mut packed = payload;
    packed.extend_from_slice(&second[..4]);
    Some(base58_encode(&packed))
}

fn base58_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let mut digits = vec![0u8];
    for byte in input {
        let mut carry = u32::from(*byte);
        for digit in &mut digits {
            carry += u32::from(*digit) << 8;
            *digit = (carry % 58) as u8;
            carry /= 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }

    let mut encoded = String::new();
    for byte in input {
        if *byte == 0 {
            encoded.push('1');
        } else {
            break;
        }
    }
    for digit in digits.iter().rev() {
        encoded.push(ALPHABET[*digit as usize] as char);
    }
    encoded
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).ok())
        .collect()
}
