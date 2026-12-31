//! Turns a PIN into what the service compares. The hash takes time and memory on purpose, because a PIN has
//! few digits. It is made here and not in the service, which stays small.

use anyhow::{Result, anyhow};
use argon2::Argon2;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Something new to mix into a PIN, so that equal PINs have different proofs.
pub fn new_salt() -> Result<String> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|e| anyhow!("the system gives no random numbers: {e}"))?;
    Ok(hex(&salt))
}

pub fn prove(pin: &str, salt: &str) -> Result<String> {
    let mut proof = [0; 32];
    // Argon2id with 19 MiB, as OWASP recommends.
    Argon2::default()
        .hash_password_into(pin.as_bytes(), salt.as_bytes(), &mut proof)
        .map_err(|e| anyhow!("the PIN cannot be checked: {e}"))?;
    Ok(hex(&proof))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depends_on_pin_and_salt() {
        let (a, b) = (new_salt().unwrap(), new_salt().unwrap());
        assert!(a != b && a.len() == 32);
        let proof = prove("1234", &a).unwrap();
        assert_eq!((proof.len(), &proof), (64, &prove("1234", &a).unwrap()));
        assert!(proof != prove("1235", &a).unwrap() && proof != prove("1234", &b).unwrap());
    }
}
