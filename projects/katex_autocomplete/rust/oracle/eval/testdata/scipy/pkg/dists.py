"""Invented file for selftest.mjs. It is parsed, never imported."""

raise RuntimeError("harvest.py must not run this file")


class toy_gen:
    r"""A toy distribution of :math:`\alpha + \beta_1`.

    .. math::

        f(x) = \frac{x}{2}

        g(x) = \sqrt{x} +
               \sqrt{1 - x}

    for :math:`0 \le x
    \le 1`.

    .. math:: \sum_{k=0}^{n} k

    .. math::
       :label: toy

       a &= \alpha \\
       b &= \beta
    """

    def _pdf(self, x):
        """Escaped: :math:`\\gamma x^2`."""
        return x


def helper():
    """No math here."""


add_newdoc("toy.special", "erfish",
    """
    .. math::

        \\int_0^z e^{-t^2} \\, dt
    """)

add_newdoc("toyfun", "Returns :math:`\\Gamma(z + 1)`.")

add_newdoc("toykey", doc="""Keyword: :math:`\\kappa_1`.""")


def eaten():
    """Without r: :math:`\theta_1 + \sigma^2` and :math:`\nu_1 \cdot \sigma`.

    .. math::

        f(x) = \nabla \cdot \phi

    Kept: :math:`\\mu_{kept}`.\nDone.
    """


def literals():
    r"""Prose :math:`\mu_{prose}`, ``:math:`\no_{inline}``` and::

        :math:`\no_{literal}`

        .. math:: \no_{literalblock}

    .. code-block:: python

        x = ":math:`\no_{code}`"

    >>> print(":math:`\no_{doctest}`")

    .. :math:`\no_{comment}`

    ..
       :math:`\no_{commentblock}`

    .. note::

       .. math:: \mu_{note}

    Unclosed :math:`\no_{open} and then `foo`, closed :math:`\mu_{after}`.
    """
