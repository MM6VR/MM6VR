MM6VR intro narration + music fix

This patch updates the SMK decoder to enable every audio track in an SMK video
and mix compatible tracks into one PCM stream. For MM6Intro, this combines
track 0 (background music) and track 1 (narration).

Install:
1. Back up your existing:
   third_party/openmm/openmm-data/src/assets/smk.rs
2. Extract this ZIP into:
   C:\MM6\MM6VR\MM6VR-main
   Allow the file to overwrite the existing smk.rs.
3. In PowerShell, build from the OpenMM workspace:

   Set-Location "C:\MM6\MM6VR\MM6VR-main\third_party\openmm"
   cargo fmt --all
   cargo build --release

video.rs does not need changes: its existing smk_audio() call receives the
combined WAV produced by SmkDecoder::extract_audio_wav().
