"""Every kind of Python declaration, with non-ASCII text in front of some of them."""

from __future__ import annotations

limit: int = 10
first, (second, *others) = 1, (2, 3)
chained = again = 4
limit = 11
type Pairs[T] = list[tuple[T, T]]


@register("größe", retries=3)
@plain
class Store(
    Base, Generic[T], metaclass=Meta
):
    name: str = "é"
    größe: Dict[str, "Item"] = {}
    _cache = None
    __slots__ = ()
    key = lambda self, item: item.id

    def __init__(
        self,
        size: int,
        /,
        *items: str,
        strict=True,
        **extra: Any,
    ):
        self.size = size

    @property
    async def _load(
        self, path: Optional[str] = None
    ) -> dict[str, list[int]]:
        """Non-ASCII before a declaration: é"""

        def helper(x):
            return x

        class Local:
            inside = 1

        local = 2
        return {}

    def __mangled(
        self,
    ): ...  # a comment after the body

    class Inner[K: Hashable, *Ts](
        Outer.Inner
    ):
        pass


if TYPE_CHECKING:
    fallback = 1

    def conditional(
        *, only
    ) -> Callable[[int, str], None]: ...

else:
    fallback = 2


def wrapped(): ...


wrapped = plain(wrapped)
