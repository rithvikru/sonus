# Sonus

Sonus is a tiny music language written in Rust. A Sonus program is a text file
full of notes. Running it turns those notes into a mono, 16-bit WAV file.

It does not use any audio libraries. The sounds and the WAV header are made in
`src/main.rs`.

## Try it

```sh
cargo run -- examples/song.sonus
```

That creates `examples/song.wav`. You can also choose the output name:

```sh
cargo run -- examples/song.sonus my-song.wav
```

## The language

Here is a complete program:

```text
tempo 120
volume 0.3
wave triangle

repeat 2
    note C4 1
    note E4 1
    note G4 2
end

chord C4 E4 G4 4
```

There is one command on each line:

- `tempo 120` sets the speed in beats per minute.
- `volume 0.3` sets the loudness from 0 to 1.
- `wave sine` chooses the sound. The choices are `sine`, `square`, `triangle`,
  and `saw`.
- `note C4 1` plays middle C for one beat.
- `chord C4 E4 G4 2` plays several notes together for two beats. The last
  value is always the length.
- `rest 0.5` waits for half a beat.
- `repeat 4` repeats everything down to its matching `end` four times. Repeats
  can go inside other repeats.

If you leave the first three settings out, they default to tempo 120, volume
0.35, and a sine wave. Commands play one after another; use `chord` when notes
should play at the same time. A setting stays changed until another command
changes it, even when a repeat starts over.

Notes go from octave 0 through 8 and can have sharps or flats, like `F#3` and
`Bb4`. A line starting with `#`, or anything after `//`, is a comment.

If no output file is given, Sonus puts the WAV beside the input file with the
same name.
