struct Fields<'a> {
    f0: i64,
    f1: &mut str,
    f2: &'static str,
    f3: &'a str,
    f4: String,
    f5: &[Vec<u8>; 4],
    f6: [u8; 8],
    f7: [u8],
    f8: *mut u8,
    f9: &u8,
    f10: u8,
    f11: Vec<u16>,
    f12: Box<[u8]>,
    f13: Result<u8, Error>,
    f14: (u16, u8),
    f15: (u8),
    f16: u8,
    f17: !,
    f18: Box<dyn A + Send>,
    f19: Box<dyn A + Sync>,
    f20: &(dyn A),
    f21: &dyn A,
    f22: fn(u8),
    f23: fn(b: u8),
    f24: fn(u8),
    f25: Box<dyn FnMut(u8)>,
    f26: Box<dyn Iterator<Item = u16>>,
    f27: Cow<'static, str>,
    f28: a::Maß,
    f29: io::Error,
    f30: <T as X>::Z,
    f31: Foo<4>,
    f32: for<'b> fn(&'b u16),
    f33: HashMap<
    K,
    V,
>,
    f34: &str,
    f35: Box<dyn Any>,
    f36: fn(()),
    f37: fn(!),
    f38: Box<dyn ::c::B<u8> + Send>,
    f39: Box<dyn for<'b> C<'b> + Send>,
    f40: ::a::B<u16>,
    f41: impl ?Sized + B,
    f42: impl ?Copy + A,
}
fn g0(p: i64) -> i64 { todo!() }
fn g1(p: &mut str) -> &mut str { todo!() }
fn g2(p: &'static str) -> &'static str { todo!() }
fn g3(p: &'a str) -> &'a str { todo!() }
fn g4(p: String) -> String { todo!() }
fn g5(p: &[Vec<u8>; 4]) -> &[Vec<u8>; 4] { todo!() }
fn g6(p: [u8; 8]) -> [u8; 8] { todo!() }
fn g7(p: [u8]) -> [u8] { todo!() }
fn g8(p: *mut u8) -> *mut u8 { todo!() }
fn g9(p: &u8) -> &u8 { todo!() }
fn g10(p: u8) -> u8 { todo!() }
fn g11(p: Vec<u16>) -> Vec<u16> { todo!() }
fn g12(p: Box<[u8]>) -> Box<[u8]> { todo!() }
fn g13(p: Result<u8, Error>) -> Result<u8, Error> { todo!() }
fn g14(p: (u16, u8)) -> (u16, u8) { todo!() }
fn g15(p: (u8)) -> (u8) { todo!() }
fn g16(p: u8) -> u8 { todo!() }
fn g17(p: !) -> ! { todo!() }
fn g18(p: Box<dyn A + Send>) -> Box<dyn A + Send> { todo!() }
fn g19(p: Box<dyn A + Sync>) -> Box<dyn A + Sync> { todo!() }
fn g20(p: &(dyn A)) -> &(dyn A) { todo!() }
fn g21(p: &dyn A) -> &dyn A { todo!() }
fn g22(p: fn(u8)) -> fn(u8) { todo!() }
fn g23(p: fn(b: u8)) -> fn(b: u8) { todo!() }
fn g24(p: fn(u8)) -> fn(u8) { todo!() }
fn g25(p: Box<dyn FnMut(u8)>) -> Box<dyn FnMut(u8)> { todo!() }
fn g26(p: Box<dyn Iterator<Item = u16>>) -> Box<dyn Iterator<Item = u16>> { todo!() }
fn g27(p: Cow<'static, str>) -> Cow<'static, str> { todo!() }
fn g28(p: a::Maß) -> a::Maß { todo!() }
fn g29(p: io::Error) -> io::Error { todo!() }
fn g30(p: <T as X>::Z) -> <T as X>::Z { todo!() }
fn g31(p: Foo<4>) -> Foo<4> { todo!() }
fn g32(p: for<'b> fn(&'b u16)) -> for<'b> fn(&'b u16) { todo!() }
fn g33(p: HashMap<
    K,
    V,
>) -> HashMap<
    K,
    V,
> { todo!() }
fn g34(p: &str) -> &str { todo!() }
fn g35(p: Box<dyn Any>) -> Box<dyn Any> { todo!() }
fn g36(p: fn(())) -> fn(()) { todo!() }
fn g37(p: fn(!)) -> fn(!) { todo!() }
fn g38(p: Box<dyn ::c::B<u8> + Send>) -> Box<dyn ::c::B<u8> + Send> { todo!() }
fn g39(p: Box<dyn for<'b> C<'b> + Send>) -> Box<dyn for<'b> C<'b> + Send> { todo!() }
fn g40(p: ::a::B<u16>) -> ::a::B<u16> { todo!() }
fn g41(p: impl ?Sized + B) -> impl ?Sized + B { todo!() }
fn g42(p: impl ?Copy + A) -> impl ?Copy + A { todo!() }
