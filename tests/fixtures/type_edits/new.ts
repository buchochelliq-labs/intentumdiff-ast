class Fields {
  f0: string = null;
  f1: string[] = null;
  f2: string = null;
  f3: string | null = null;
  f4: string | undefined = null;
  f5: null | string = null;
  f6: string | null = null;
  f7: A | B[] = null;
  f8: A & B = null;
  f9: A | C = null;
  f10: A | B | null = null;
  f11: string[] = null;
  f12: Promise<number> = null;
  f13: Map<string, T> = null;
  f14: [number, string, string] = null;
  f15: [b: number] = null;
  f16: [number, string] = null;
  f17: [A] = null;
  f18: (b: number) => void = null;
  f19: (a?: number) => void = null;
  f20: (a: number) => string = null;
  f21: (...a: A[]) => void = null;
  f22: "b" = null;
  f23: "a" = null;
  f24: { a: B } = null;
  f25: {
  a: A
} = null;
  f26: keyof B = null;
  f27: T extends A ? B : D = null;
  f28: typeof b = null;
  f29: string = null;
  f30: A[] | B = null;
  f31: N.B = null;
  f32: Größen = null;
  f33: `a${C}` = null;
  f34: string = null;
  f35 = null;
  f36: (b) => void = null;
  f37: [number, A] = null;
  f38: string | null | undefined = null;
  f39: `${A}${C}` = null;
  f40: null = null;
  f41: string = null;
  f42: string | null | undefined = null;
  f43: A | B = null;
}
function g0(p: string): string {}
function g1(p: string[]): string[] {}
function g2(p: string): string {}
function g3(p: string | null): string | null {}
function g4(p: string | undefined): string | undefined {}
function g5(p: null | string): null | string {}
function g6(p: string | null): string | null {}
function g7(p: A | B[]): A | B[] {}
function g8(p: A & B): A & B {}
function g9(p: A | C): A | C {}
function g10(p: A | B | null): A | B | null {}
function g11(p: string[]): string[] {}
function g12(p: Promise<number>): Promise<number> {}
function g13(p: Map<string, T>): Map<string, T> {}
function g14(p: [number, string, string]): [number, string, string] {}
function g15(p: [b: number]): [b: number] {}
function g16(p: [number, string]): [number, string] {}
function g17(p: [A]): [A] {}
function g18(p: (b: number) => void): (b: number) => void {}
function g19(p: (a?: number) => void): (a?: number) => void {}
function g20(p: (a: number) => string): (a: number) => string {}
function g21(p: (...a: A[]) => void): (...a: A[]) => void {}
function g22(p: "b"): "b" {}
function g23(p: "a"): "a" {}
function g24(p: { a: B }): { a: B } {}
function g25(p: {
  a: A
}): {
  a: A
} {}
function g26(p: keyof B): keyof B {}
function g27(p: T extends A ? B : D): T extends A ? B : D {}
function g28(p: typeof b): typeof b {}
function g29(p: string): string {}
function g30(p: A[] | B): A[] | B {}
function g31(p: N.B): N.B {}
function g32(p: Größen): Größen {}
function g33(p: `a${C}`): `a${C}` {}
function g34(p: string): string {}
function g35(p) {}
function g36(p: (b) => void): (b) => void {}
function g37(p: [number, A]): [number, A] {}
function g38(p: string | null | undefined): string | null | undefined {}
function g39(p: `${A}${C}`): `${A}${C}` {}
function g40(p: null): null {}
function g41(p: string): string {}
function g42(p: string | null | undefined): string | null | undefined {}
function g43(p: A | B): A | B {}
