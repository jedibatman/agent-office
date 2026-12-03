//! Agent Office core: the data model, errors and the SQLite store.

pub mod db;
pub mod error;
pub mod model;
pub mod pages;
pub mod shapes;
pub mod store;

pub use db::open;
pub use error::Error;
pub use pages::{PublishInput, Published};
pub use store::Store;
