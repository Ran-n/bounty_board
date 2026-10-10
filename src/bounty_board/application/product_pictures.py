#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/10/09 18:29:35.873863
Revised: 2026/10/09 18:29:35.873863

Use case: keep a local copy of product pictures (see ``SavedPictures``): the
list's picture of every product, and every picture on the product pages read
this session. Pictures of a page just opened are saved straight away
(``save``), so they show from the copy the next time.
"""

from bounty_board.application.ports.pictures import PictureFiles
from bounty_board.application.ports.store import UnitOfWorkFactory
from bounty_board.application.products import Products
from bounty_board.application.saved_pictures import SavedPictures


class ProductPictures(SavedPictures):
    def __init__(self, uow: UnitOfWorkFactory, files: PictureFiles, products: Products) -> None:
        super().__init__(files, "product")
        self._uow = uow
        self._products = products

    def _wanted(self) -> list[str]:
        with self._uow() as uow:
            listed = [t.product.image for t in uow.products.tracked() if t.product.image]
        return listed + self._products.page_pictures()
