//! Every kind of Rust declaration.
use std::fmt;

impl Größe {
	pub const fn new(
		size: u32,
	) -> Self {
		Größe(size, ())
	}
	pub(crate) async unsafe extern "C" fn go<
		T,
	>(
		mut self: Box<Self>,
		_: u8,
		(a, b): (u8, u8),
		mut c: &str,
	) where
		T: Sized,
	{
	}
	fn by_ref<'a>(
		&'a mut self,
		#[cfg(test)] label: &'a str,
	) -> &'a mut u32 {
		fn helper() {}
		pub struct Local {
			pub inside: u8,
		}
		const HIDDEN: u8 = 1;
		&mut self.0
	}
	pub(self) fn private(self) {}
}

/// A tuple struct. /* not /* nested */ code */
#[derive(Debug, Clone)]
#[serde(rename = "größe")]
pub struct Größe(pub u32, ());

pub struct Unit;
struct Empty(());
pub(crate) struct Store<
	'a,
	K: Clone = u8,
	const N: usize = 3,
> where
	K: Copy,
{
	pub(in crate::a) items:
		&'a mut [K; 4],
	r#type: *mut K,
	#[serde(skip)] /* é */
	pub label: String,
}
union Bits {
	whole: u32,
	half: [u16; 2],
}

pub enum Shape {
	Dot = 1,
	Dash = (b'a'),
	#[old]
	Circle(f64, Unit),
	Named {
		größe: u8,
	},
	Nothing(()),
}

impl<'a, K> fmt::Display
	for Store<'a, K>
{
	fn fmt(
		&self,
		f: &mut fmt::Formatter<'_>,
	) -> fmt::Result {
		Ok(())
	}
}
impl From<u8> for Unit {
	fn from(value: u8) -> Self {
		Unit
	}
}
impl From<u16> for Unit {
	fn from(value: u16) -> Self {
		Unit
	}
}
impl<T: Visitor> Visitor for &T {
	type Out = T::Out;
	const LIMIT: u8 = 1;
}

pub unsafe trait Visitor<T = u8>:
	Send + 'static
{
	type Out;
	const LIMIT: u8;
	fn visit(
		&self,
		value: T,
	) -> Self::Out;
	fn make() -> Self
	where
		Self: Sized,
	{
		todo!()
	}
}

extern "C" {
	pub fn call(x: i32, ...);
	static mut COUNT: u32;
}
type Callback<T> = Box<
	dyn Fn(&str) -> Result<(), T>
		+ Send
		+ 'static,
>;
pub static NAME: &str = "é";
const QUOTE: char = '\'';
mod inner {
	pub fn shown() -> ! {
		loop {}
	}
	fn hidden() -> impl Fn(u8) -> u8 {
		|x| x
	}
}
fn of_unit(_: ()) {}
pub mod elsewhere;
macro_rules! ignored {
	() => {
		fn not_listed() {}
	};
}
