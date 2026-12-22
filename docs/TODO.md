# TODO

- [ ] Spectate mode on mobile devices needs a menu button to view the menu in order to quit out of the replay.
  iOS: done (a Menu button at the top right in replays and spectated games); Android still to do.
- [ ] Implement Dakota's mobile "big screen" launcher UI for controlling the launcher via controller.
- [ ] D-pad quick chat integration from the launcher working in EmissaryRecomp and Dolphin games (where applicable).
- [ ] Android: steadier input delay on mobile data. Written (`core/include/BrawlOnline/Rollback/LinkSwing.h`): the delay
  follows the last 30 s of ping, always at least 1 frame more on mobile data, at most 3 more. Left: check the "input
  delay" lines in logs from real mobile data matches (they say the ping and its swing over the 30 s), then release it.
