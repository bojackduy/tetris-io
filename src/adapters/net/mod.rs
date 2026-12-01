//! Multiplayer rooms over WebSocket.
//!
//! The host runs a [`server::RoomServer`] on a local port and joins it like any
//! other player. Because the transport is plain HTTP + WebSocket, the port can be
//! published through an HTTP tunnel (ngrok, cloudflared, …) and joined by URL.

pub mod client;
mod io;
pub mod room;
pub mod server;
pub mod url;
pub mod wire;

pub use client::{NetClient, NetEvent};
pub use server::RoomServer;
pub use url::{Endpoint, parse_endpoint};
pub use wire::{ClientMsg, Matrix, PlayerInfo, ResultRow, RoomConf, ServerMsg};
