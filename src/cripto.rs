use std::fmt;

use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use unicode_normalization::UnicodeNormalization;
use zeroize::{Zeroize, Zeroizing};

pub const TAMANHO_SAL: usize = 16;
const TAMANHO_NONCE: usize = 24;

#[derive(Debug, PartialEq)]
pub enum Erro {
    /// Senha errada ou dados alterados: a cifra autenticada não distingue os dois casos.
    NaoAbriu,
    ParametrosInvalidos,
    SemMemoria,
    SemAleatorio,
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Erro::NaoAbriu => "Senha incorreta ou dados alterados",
            Erro::ParametrosInvalidos => "O cofre pede uma proteção de senha fora dos limites aceitos",
            Erro::SemMemoria => "Falta memória para abrir o cofre",
            Erro::SemAleatorio => "O sistema não forneceu números aleatórios",
        })
    }
}

impl std::error::Error for Erro {}

/// Chave de 256 bits, apagada da memória ao sair de uso.
pub struct Chave(Zeroizing<[u8; 32]>);

impl Chave {
    pub fn nova() -> Result<Self, Erro> {
        let mut bytes = Zeroizing::new([0; 32]);
        getrandom::fill(&mut *bytes).map_err(|_| Erro::SemAleatorio)?;
        Ok(Chave(bytes))
    }

    pub fn de_bytes(bytes: &[u8]) -> Result<Self, Erro> {
        let mut chave = Zeroizing::new([0; 32]);
        if bytes.len() != chave.len() {
            return Err(Erro::NaoAbriu);
        }
        chave.copy_from_slice(bytes);
        Ok(Chave(chave))
    }

    pub fn bytes(&self) -> &[u8] {
        &*self.0
    }
}

/// Custo do Argon2id. Fica no arquivo do cofre, para poder aumentar sem quebrar cofres antigos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Custo {
    pub memoria_kib: u32,
    pub passadas: u32,
    pub faixas: u32,
}

impl Custo {
    pub const PADRAO: Custo = Custo { memoria_kib: 256 * 1024, passadas: 3, faixas: 1 };

    /// Um arquivo adulterado não pode esgotar a memória nem travar o computador.
    fn conferir(self) -> Result<Params, Erro> {
        let aceito = (19 * 1024..=1024 * 1024).contains(&self.memoria_kib)
            && (1..=16).contains(&self.passadas)
            && (1..=16).contains(&self.faixas);
        if !aceito {
            return Err(Erro::ParametrosInvalidos);
        }
        Params::new(self.memoria_kib, self.passadas, self.faixas, Some(32))
            .map_err(|_| Erro::ParametrosInvalidos)
    }
}

pub fn aleatorio<const N: usize>() -> Result<[u8; N], Erro> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Erro::SemAleatorio)?;
    Ok(bytes)
}

/// Transforma a senha mestre em chave. Demora de propósito: chamar fora da thread da interface.
pub fn derivar(senha: &str, sal: &[u8; TAMANHO_SAL], custo: Custo) -> Result<Chave, Erro> {
    let params = custo.conferir()?;
    // "ã" pode chegar como um ou dois caracteres, conforme o teclado; os dois precisam abrir o cofre.
    let mut normal = Zeroizing::new(String::with_capacity(senha.len() * 3));
    normal.extend(senha.nfc());

    let mut memoria = Vec::new();
    memoria.try_reserve_exact(params.block_count()).map_err(|_| Erro::SemMemoria)?;
    memoria.resize(params.block_count(), Block::new());

    let mut chave = Zeroizing::new([0; 32]);
    let resultado = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(normal.as_bytes(), sal, &mut *chave, &mut memoria);
    memoria.iter_mut().for_each(Zeroize::zeroize);
    resultado.map_err(|_| Erro::ParametrosInvalidos)?;
    Ok(Chave(chave))
}

/// Devolve nonce + texto cifrado. O `contexto` não é gravado, mas precisa ser igual para decifrar.
pub fn cifrar(chave: &Chave, contexto: &[u8], dados: &[u8]) -> Result<Vec<u8>, Erro> {
    let nonce: [u8; TAMANHO_NONCE] = aleatorio()?;
    let cifrado = cifra(chave)
        .encrypt(&XNonce::from(nonce), Payload { msg: dados, aad: contexto })
        .map_err(|_| Erro::SemMemoria)?;
    Ok([&nonce[..], &cifrado].concat())
}

pub fn decifrar(chave: &Chave, contexto: &[u8], dados: &[u8]) -> Result<Zeroizing<Vec<u8>>, Erro> {
    let (nonce, cifrado) = dados.split_first_chunk::<TAMANHO_NONCE>().ok_or(Erro::NaoAbriu)?;
    cifra(chave)
        .decrypt(&XNonce::from(*nonce), Payload { msg: cifrado, aad: contexto })
        .map(Zeroizing::new)
        .map_err(|_| Erro::NaoAbriu)
}

fn cifra(chave: &Chave) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new((&*chave.0).into())
}

/// Sem recuperação e com o arquivo copiável, a senha mestre é a única barreira.
pub fn senha_forte(senha: &str) -> bool {
    zxcvbn::zxcvbn(senha, &[]).score() >= zxcvbn::Score::Three
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVE: Custo = Custo { memoria_kib: 19 * 1024, passadas: 1, faixas: 1 };

    #[test]
    fn argon2id_confere_com_a_implementacao_de_referencia() {
        // RFC 9106 usa chave secreta e dados extras; este vetor é o do repositório phc-winner-argon2.
        let params = Params::new(65536, 2, 1, Some(32)).unwrap();
        let mut saida = [0; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(b"password", b"somesalt", &mut saida)
            .unwrap();
        let hex: String = saida.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "09316115d5cf24ed5a15a31a3ba326e5cf32edc24702987c02b6566f61913cf7");
    }

    #[test]
    fn cifra_e_decifra_com_nonce_novo_a_cada_vez() {
        let chave = Chave::nova().unwrap();
        let a = cifrar(&chave, b"ctx", b"segredo").unwrap();
        let b = cifrar(&chave, b"ctx", b"segredo").unwrap();
        assert_ne!(a, b);
        assert_eq!(&**decifrar(&chave, b"ctx", &a).unwrap(), b"segredo");
    }

    #[test]
    fn recusa_qualquer_byte_alterado_chave_ou_contexto_errado() {
        let chave = Chave::nova().unwrap();
        let bom = cifrar(&chave, b"ctx", b"segredo").unwrap();
        for i in 0..bom.len() {
            let mut ruim = bom.clone();
            ruim[i] ^= 1;
            assert!(decifrar(&chave, b"ctx", &ruim).is_err(), "byte {i}");
        }
        for fim in 0..bom.len() {
            assert!(decifrar(&chave, b"ctx", &bom[..fim]).is_err(), "cortado em {fim}");
        }
        assert!(decifrar(&chave, b"outro", &bom).is_err());
        assert!(decifrar(&Chave::nova().unwrap(), b"ctx", &bom).is_err());
    }

    #[test]
    fn a_mesma_senha_acentuada_gera_a_mesma_chave() {
        let sal = [7; TAMANHO_SAL];
        let composta = derivar("cora\u{e7}\u{e3}o", &sal, LEVE).unwrap();
        let decomposta = derivar("corac\u{327}a\u{303}o", &sal, LEVE).unwrap();
        assert!(composta.bytes() == decomposta.bytes());
        assert!(composta.bytes() != derivar("coracao", &sal, LEVE).unwrap().bytes());
        assert!(composta.bytes() != derivar("cora\u{e7}\u{e3}o", &[8; TAMANHO_SAL], LEVE).unwrap().bytes());
    }

    #[test]
    fn recusa_custo_abusivo_antes_de_reservar_memoria() {
        for custo in [
            Custo { memoria_kib: u32::MAX, ..LEVE },
            Custo { memoria_kib: 8, ..LEVE },
            Custo { passadas: u32::MAX, ..LEVE },
            Custo { passadas: 0, ..LEVE },
            Custo { faixas: 1000, ..LEVE },
        ] {
            assert_eq!(derivar("x", &[0; TAMANHO_SAL], custo).err(), Some(Erro::ParametrosInvalidos));
        }
    }

    #[test]
    fn mede_a_forca_da_senha_mestre() {
        for fraca in ["", "123456", "senha123", "password1"] {
            assert!(!senha_forte(fraca), "{fraca}");
        }
        assert!(senha_forte("tamanduá-lilás-gosta-de-pão"));
    }
}
