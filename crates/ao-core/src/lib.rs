//! Agent Office core: the data model, errors and the SQLite store.

pub mod db;
pub mod error;
pub mod model;

pub use db::open;
pub use error::Error;
