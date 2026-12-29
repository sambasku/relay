//! Tiket game dari API. Relay hanya pegang kunci publik.

use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::Deserialize;

pub const AUDIENCE: &str = "sambasku-relay";

pub const MAX_TICKET_LEN: usize = 2048;

#[derive(Debug, Deserialize)]
pub struct Ticket {
    pub sub: String,
    pub jti: String,
    pub name: Option<String>,
    pub guest: bool,
}

#[derive(Clone)]
pub struct Verifier {
    key: DecodingKey,
}

impl Verifier {
    pub fn from_pem(public_pem: &str) -> Result<Self, String> {
        if public_pem.trim().is_empty() {
            return Err("kunci publik kosong".into());
        }
        let key = DecodingKey::from_rsa_pem(public_pem.as_bytes()).map_err(|e| e.to_string())?;
        Ok(Self { key })
    }

    pub fn verify(&self, token: &str) -> Result<Ticket, String> {
        if token.is_empty() || token.len() > MAX_TICKET_LEN {
            return Err("tiket terlalu panjang".into());
        }
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[AUDIENCE]);
        validation.set_required_spec_claims(&["exp", "aud", "sub"]);
        validation.leeway = 5;
        let ticket = decode::<Ticket>(token, &self.key, &validation)
            .map(|data| data.claims)
            .map_err(|e| e.to_string())?;
        if ticket.sub.trim().is_empty() || ticket.jti.trim().is_empty() {
            return Err("tiket tidak lengkap".into());
        }
        Ok(ticket)
    }
}

pub fn verify(token: &str, public_pem: &str) -> Result<Ticket, String> {
    Verifier::from_pem(public_pem)?.verify(token)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{encode, EncodingKey, Header};
    use serde::Serialize;

    // Kunci uji sekali pakai. Bukan kunci API.
    const PRIVATE: &str = include_str!("../tests/ticket-test.key");
    const PUBLIC: &str = include_str!("../tests/ticket-test.pub");

    #[derive(Serialize)]
    struct Claims {
        sub: String,
        jti: String,
        name: String,
        guest: bool,
        aud: String,
        exp: usize,
    }

    fn sign(aud: &str, exp: usize) -> String {
        sign_jti(aud, exp, "jti-1")
    }

    fn sign_jti(aud: &str, exp: usize, jti: &str) -> String {
        let claims = Claims {
            sub: "u1".into(),
            jti: jti.into(),
            name: "Siti".into(),
            guest: false,
            aud: aud.into(),
            exp,
        };
        encode(
            &Header::new(Algorithm::RS256),
            &claims,
            &EncodingKey::from_rsa_pem(PRIVATE.as_bytes()).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn tiket_sah_diterima() {
        let token = sign(AUDIENCE, 4_102_444_800);
        let ticket = verify(&token, PUBLIC).unwrap();
        assert_eq!(ticket.name.as_deref(), Some("Siti"));
        assert!(!ticket.guest);
    }

    #[test]
    fn tiket_kedaluwarsa_ditolak() {
        let token = sign(AUDIENCE, 1);
        assert!(verify(&token, PUBLIC).is_err());
    }

    #[test]
    fn tiket_beda_audience_ditolak() {
        let token = sign("lain", 4_102_444_800);
        assert!(verify(&token, PUBLIC).is_err());
    }

    #[test]
    fn tiket_terlalu_panjang_ditolak() {
        assert!(verify(&"a".repeat(MAX_TICKET_LEN + 1), PUBLIC).is_err());
    }

    #[test]
    fn kunci_kosong_ditolak() {
        assert!(Verifier::from_pem("").is_err());
        assert!(verify("abc", "").is_err());
    }

    #[test]
    fn tiket_tanpa_jti_ditolak() {
        #[derive(Serialize)]
        struct NoJti {
            sub: String,
            name: String,
            guest: bool,
            aud: String,
            exp: usize,
        }
        let token = encode(
            &Header::new(Algorithm::RS256),
            &NoJti {
                sub: "u1".into(),
                name: "Siti".into(),
                guest: false,
                aud: AUDIENCE.into(),
                exp: 4_102_444_800,
            },
            &EncodingKey::from_rsa_pem(PRIVATE.as_bytes()).unwrap(),
        )
        .unwrap();
        assert!(verify(&token, PUBLIC).is_err());
    }
}
