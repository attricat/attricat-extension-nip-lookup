//! Host-independent rules of the company lookup: reading a tax number,
//! reading what the registers answer, splitting addresses into fields, and
//! the texts the record action shows.

pub mod address;
pub mod company;
pub mod date;
pub mod number;
pub mod registers;
pub mod texts;

pub use company::{Company, Field, Lookup};
pub use number::TaxNumber;
