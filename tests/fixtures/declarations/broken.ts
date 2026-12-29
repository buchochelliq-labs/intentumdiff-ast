class Handler {
  @((() => decorate(extra, target.value))())
  run(value: string) {}

  @First("é")
  @((
    (): Decorator =>
    (target, key, descriptor) => decorate(extra, descriptor.value)
  )())
  stop() {}

  @Known()
  start() {}
}
