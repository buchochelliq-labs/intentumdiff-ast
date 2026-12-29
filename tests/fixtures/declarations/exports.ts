import { source } from "x"
function plain(): void {}
export default plain
enum Flags { None, Read = 1 << 1, Write = (1 << 2), All = Read | Write }
const comment = /^\/\/ ?/, other = /[/*]'/g
type Loose = "a" | "b" // é
class Bare {
  first = source
  static readonly second = source; third
  async
  fourth?: string
  readonly
  fifth =
    source
}
const { a, b } = source, literal = { method() {}, key: function () {} }
const { c, d }: Options = source
export { a, type Loose }
export { b } from "x"
