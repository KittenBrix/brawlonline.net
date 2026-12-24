# TODO

- [x] Spectate mode on mobile devices needs a menu button to view the menu in order to quit out of the replay.
  Done: a Menu button at the top right in replays and spectated games, on iOS and Android (EmissaryRecomp and Dolphin).
- [ ] Implement Dakota's mobile "big screen" launcher UI for controlling the launcher via controller.
- [ ] D-pad quick chat integration from the launcher working in EmissaryRecomp and Dolphin games (where applicable).
- [ ] Android: steadier input delay on mobile data. The delay picked before each game follows the ping's swings over
  only about the last second (`OwnSwing`, `SettingInputDelay` in `core/src/Rollback/GameplaySession.cpp`), so a calm
  moment adds nothing and a spike can add far too much, for the whole game. Plan: remember about 30 s of ping, always at
  least 1 frame more on mobile data, at most about 3 more. Android only; check against logs from real mobile data matches.
