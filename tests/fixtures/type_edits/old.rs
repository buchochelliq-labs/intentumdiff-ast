struct Fields<'a> {
    f0: i32,
    f1: &str,
    f2: &'a str,
    f3: &str,
    f4: &str,
    f5: &[Vec<u8>],
    f6: [u8; 4],
    f7: [u8; N],
    f8: *const u8,
    f9: *const u8,
    f10: Option<u8>,
    f11: Vec<u8>,
    f12: Vec<u8>,
    f13: Result<(), Error>,
    f14: (u8, u16),
    f15: (u8,),
    f16: (u8),
    f17: (),
    f18: Box<dyn A>,
    f19: Box<dyn A + Send>,
    f20: &dyn A,
    f21: &(dyn A + Send),
    f22: fn(u8) -> u8,
    f23: fn(a: u8),
    f24: fn(),
    f25: Box<dyn Fn(u8)>,
    f26: Box<dyn Iterator<Item = u8>>,
    f27: Cow<'a, str>,
    f28: a::Größe,
    f29: std::io::Error,
    f30: <T as X>::Y,
    f31: Foo<3>,
    f32: for<'b> fn(&'b u8),
    f33: HashMap<K,V>,
    f34: &&str,
    f35: Box<dyn Any + 'static>,
    f36: fn(),
    f37: fn(()),
    f38: Box<dyn ::a::B<u8> + Send>,
    f39: Box<dyn for<'b> A<'b> + Send>,
    f40: ::a::B<u8>,
    f41: impl ?Sized + A,
    f42: impl ?Sized + A,
}
fn g0(p: i32) -> i32 { todo!() }
fn g1(p: &str) -> &str { todo!() }
fn g2(p: &'a str) -> &'a str { todo!() }
fn g3(p: &str) -> &str { todo!() }
fn g4(p: &str) -> &str { todo!() }
fn g5(p: &[Vec<u8>]) -> &[Vec<u8>] { todo!() }
fn g6(p: [u8; 4]) -> [u8; 4] { todo!() }
fn g7(p: [u8; N]) -> [u8; N] { todo!() }
fn g8(p: *const u8) -> *const u8 { todo!() }
fn g9(p: *const u8) -> *const u8 { todo!() }
fn g10(p: Option<u8>) -> Option<u8> { todo!() }
fn g11(p: Vec<u8>) -> Vec<u8> { todo!() }
fn g12(p: Vec<u8>) -> Vec<u8> { todo!() }
fn g13(p: Result<(), Error>) -> Result<(), Error> { todo!() }
fn g14(p: (u8, u16)) -> (u8, u16) { todo!() }
fn g15(p: (u8,)) -> (u8,) { todo!() }
fn g16(p: (u8)) -> (u8) { todo!() }
fn g17(p: ()) -> () { todo!() }
fn g18(p: Box<dyn A>) -> Box<dyn A> { todo!() }
fn g19(p: Box<dyn A + Send>) -> Box<dyn A + Send> { todo!() }
fn g20(p: &dyn A) -> &dyn A { todo!() }
fn g21(p: &(dyn A + Send)) -> &(dyn A + Send) { todo!() }
fn g22(p: fn(u8) -> u8) -> fn(u8) -> u8 { todo!() }
fn g23(p: fn(a: u8)) -> fn(a: u8) { todo!() }
fn g24(p: fn()) -> fn() { todo!() }
fn g25(p: Box<dyn Fn(u8)>) -> Box<dyn Fn(u8)> { todo!() }
fn g26(p: Box<dyn Iterator<Item = u8>>) -> Box<dyn Iterator<Item = u8>> { todo!() }
fn g27(p: Cow<'a, str>) -> Cow<'a, str> { todo!() }
fn g28(p: a::Größe) -> a::Größe { todo!() }
fn g29(p: std::io::Error) -> std::io::Error { todo!() }
fn g30(p: <T as X>::Y) -> <T as X>::Y { todo!() }
fn g31(p: Foo<3>) -> Foo<3> { todo!() }
fn g32(p: for<'b> fn(&'b u8)) -> for<'b> fn(&'b u8) { todo!() }
fn g33(p: HashMap<K,V>) -> HashMap<K,V> { todo!() }
fn g34(p: &&str) -> &&str { todo!() }
fn g35(p: Box<dyn Any + 'static>) -> Box<dyn Any + 'static> { todo!() }
fn g36(p: fn()) -> fn() { todo!() }
fn g37(p: fn(())) -> fn(()) { todo!() }
fn g38(p: Box<dyn ::a::B<u8> + Send>) -> Box<dyn ::a::B<u8> + Send> { todo!() }
fn g39(p: Box<dyn for<'b> A<'b> + Send>) -> Box<dyn for<'b> A<'b> + Send> { todo!() }
fn g40(p: ::a::B<u8>) -> ::a::B<u8> { todo!() }
fn g41(p: impl ?Sized + A) -> impl ?Sized + A { todo!() }
fn g42(p: impl ?Sized + A) -> impl ?Sized + A { todo!() }
