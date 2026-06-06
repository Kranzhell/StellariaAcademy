pub mod config;
pub mod core;
pub mod entities;
pub mod modules;

pub async fn hello_world() -> &'static str {
    "Hello, world!"
}
