#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 14:51:27.856893
Revised: 2026/10/09 15:48:41.470574

Port: where the product list comes from (the official site's product page).
"""

from typing import Protocol

from bounty_board.domain.products import Product, ProductDetails


class ProductSource(Protocol):
    def fetch_products(self) -> list[Product]:
        """Every product listed, newest first, as the site orders them (repeats possible).

        Raises ``SourceError`` when the list can't be read, ``SiteLayoutError``
        when it reads as empty.
        """
        ...

    def fetch_details(self, link: str) -> ProductDetails:
        """What the product's own page says beyond the list. Raises ``SourceError`` when it can't be read."""
        ...
