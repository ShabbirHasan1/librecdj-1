# CHANGELOG

## Unreleased

### General
- Improve loop visualization

### Gui
- Turn waveform gradients into const `LazyCell`


## v0.6.0 -- 05.09.2025

### General
- 🖼 Display cover images 
- ✏️Safe played tracks to a history playlist
- 🌊Better waveform rendering and the possibility to zoom in out of waveform
- 🚦Loops are now visualized on the waveform

### Gui
- fix panic if window is relatively small

### libbackend
- library: refactor initialization of library & history paths, improve user facing error message
- keybindings: Make toggle fullscreen mappable and add to default keyboard mappings
- keybindings: Fix changing tempo only of selected deck


## v0.5.3 -- 10.08.2025

### General
- cleanup: remove some debug printlns
- Added support to mark tracks as played

### Backend
- keyhandling: Fix if a key combination results in a character, that we emit the proper key event
- mappings: Update `en_US.ron` keyboard mapping
- fix panic in `char_pos_to_byte_pos`
- denonsc2000: refactorings + set 4th loop size to 32beats

### libplayer
- fix panic because of wrong bound checks in `get_sample_or_zero`
- improve reverse loops
- fix: handle situation where getting system time fails #125

### Gui
- fix virtuallist not using full height
- fix egui not starting on old systems

## v0.5.2 -- 31.05.2025

### General
- readme: show a screenshot of the gui version

### Backend
- jack: improve error message if we can't connect to JACK
- Use proper byte position for key event string manipulation 

### GUI
- Switch to eframe fork with better key events                                                                                                                                      



## v0.5.1 -- 30.05.2025

### nix
- Fix nix output being bin/gui instead of bin/librecdj

## v0.5.0 -- 30.05.2025

This release was all about the transition from tui to gui. 
The feature set and aesthetics are the same. This helped in
having a clear & minimal reachable goal .

### GUI
- Implement popups
- library: fix sections being cut off
- library: fix normal files being rendered in only one column
- fix waveform overview
- Add deck indicator
- Improve error reporting
- Improve error reporting when we can't connect to JACK server

### libbackend
- keybindings: Fix in en_US that Shift + m and Shift + n were not working properly

### tui
- removed and replaced with the egui version

## v0.4.0 -- 12.05.2025
- Some refactorings on libbackend::library (see #49)
- Fix keybindings missing Alt-{Up|Down} for moving playlist items
- Fix playlists not being sorted by name
- Add support for .ogg files (@sonnenteich)
- Update Dummy mapping to be in sync with the MidiMapping trait again (@sonnenteich)
- Fix resampler panicing when setting out of bounds tempo

## v0.3.0 -- 17.10.2024

### libbackend
- Add support for custom keybindings. They are loaded from `~/.config/librecdj/keyboard.ron`.

## v0.2.0 -- 27.09.2024

### General
- Update nix files to support package building
- a lot of bug fixes left and right

### libmetadata
- Upgrade lofty

### libbackend
- Create libbackend crate which holds the backend
- implement support for midi controllers
  - add support for Denon SC2000 midi controller

### tui
- Restructure tui widgets
- Move out backend code


## v0.1.0 -- 15-02-2024

### librecdj
- Add conversion of openkey & traditional key notations to lancelot notation
- Change keybindings for yxcv to change tempo of all decks, and win+x,y,c,v to change tempo for selected deck 
- Add jump & move to section

### libkeynotation
- initial release
- fix panic because of overseen todo!
- implement transposing

### libmetadata
- initial release
- use lofty for tag reading
- add support for flac, wav, aiff...

### libplayer
- Fix bug in resampler where pitch couldnt get changed if `sample_rate_in` == `sample_rate_out`
- Update rubato to 0.14.1
- Switch to git version of symphonia at commit b157bb5
- Add support for flac/wav/aiff

