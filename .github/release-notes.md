- **Fix: the engine no longer fails to start when the second GPU set in Settings isn't there.** On a
  computer with one graphics card, a second GPU saved earlier (for example "cuda2" from a computer with
  more cards) stopped sd-server with "backend 'cuda2' was not found", for every model. Settings hides
  the second GPU choice when there is only one card, so it could not be turned off there. Kokon now
  checks the engine's list of cards before it starts and leaves out a second GPU that isn't on the
  list. The setting itself is kept, so it works again once that card is back.
