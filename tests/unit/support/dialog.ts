/**
 * jsdom n'implémente pas la boîte modale : cette doublure ouvre et ferme la boîte, sans fond
 * inerte, et reprend du vrai comportement ce qui compte pour les tests : `showModal` sur une
 * boîte ouverte lève une erreur, `close` émet l'évènement `close`.
 */
HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) {
  if (this.open) throw new DOMException("boîte déjà ouverte", "InvalidStateError");
  this.open = true;
};

HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) {
  if (!this.open) return;
  this.open = false;
  this.dispatchEvent(new Event("close"));
};
