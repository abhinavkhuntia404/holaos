//! HOLA OS User Management & Authentication (FR-801, FR-802)
//! Salted cryptographic hash verification (zero plaintext password storage),
//! user accounts (root & default), and active session tracking.

#![allow(dead_code)]

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use spin::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserRole {
    Administrator,
    Standard,
}

use super::crypto::{ct_eq_32, pbkdf2_sha256};

const PBKDF2_ITERATIONS: u32 = 1000;

#[derive(Debug, Clone)]
pub struct UserAccount {
    pub uid: u32,
    pub username: String,
    pub role: UserRole,
    pub home_dir: String,
    pub password_hash: [u8; 32],
    pub salt: [u8; 16],
}

/// Derive a 256-bit salted password digest using PBKDF2-HMAC-SHA256
pub fn hash_password(password: &str, salt: &[u8; 16]) -> [u8; 32] {
    pbkdf2_sha256(password.as_bytes(), salt, PBKDF2_ITERATIONS)
}

pub struct UserManager {
    pub users: Vec<UserAccount>,
    pub current_uid: u32,
    next_uid: u32,
}

impl UserManager {
    pub const fn new() -> Self {
        Self {
            users: Vec::new(),
            current_uid: 0,
            next_uid: 1000,
        }
    }

    pub fn init(&mut self) {
        if !self.users.is_empty() {
            return;
        }
        let root_salt: [u8; 16] = *b"HOLA_ROOT_SALT00";
        self.users.push(UserAccount {
            uid: 0,
            username: String::from("root"),
            role: UserRole::Administrator,
            home_dir: String::from("/hola"),
            password_hash: hash_password("hola", &root_salt),
            salt: root_salt,
        });

        let def_salt: [u8; 16] = *b"HOLA_USER_SALT10";
        self.users.push(UserAccount {
            uid: 1000,
            username: String::from("default"),
            role: UserRole::Standard,
            home_dir: String::from("/hola/users/default"),
            password_hash: hash_password("hola", &def_salt),
            salt: def_salt,
        });
        self.next_uid = 1001;
        self.current_uid = 0;
    }

    pub fn create_user(&mut self, username: &str, password: &str, role: UserRole) -> Result<u32, &'static str> {
        if self.users.iter().any(|u| u.username == username) {
            return Err("user: account already exists");
        }
        let uid = self.next_uid;
        self.next_uid += 1;
        let mut salt = *b"HOLA_USR_0000000";
        salt[12..16].copy_from_slice(&uid.to_le_bytes());
        self.users.push(UserAccount {
            uid,
            username: String::from(username),
            role,
            home_dir: alloc::format!("/hola/users/{}", username),
            password_hash: hash_password(password, &salt),
            salt,
        });
        Ok(uid)
    }

    pub fn authenticate(&mut self, username: &str, password: &str) -> Result<u32, &'static str> {
        let user = self
            .users
            .iter()
            .find(|u| u.username == username)
            .ok_or("auth: unknown user")?;
        let candidate = hash_password(password, &user.salt);
        if ct_eq_32(&candidate, &user.password_hash) {
            self.current_uid = user.uid;
            Ok(user.uid)
        } else {
            Err("auth: invalid credentials")
        }
    }

    pub fn current_user(&self) -> Option<&UserAccount> {
        self.users.iter().find(|u| u.uid == self.current_uid)
    }
}

pub static USER_MGR: Mutex<UserManager> = Mutex::new(UserManager::new());

pub fn init_users() {
    USER_MGR.lock().init();
}

pub fn current_username() -> String {
    USER_MGR
        .lock()
        .current_user()
        .map(|u| u.username.clone())
        .unwrap_or_else(|| String::from("root"))
}
