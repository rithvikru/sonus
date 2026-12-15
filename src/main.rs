use std::env;
use std::f32::consts::TAU;
use std::fs;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wave {
    Sine,
    Square,
    Triangle,
    Saw,
}

#[derive(Debug, PartialEq)]
enum Command {
    Tempo(f32),
    Volume(f32),
    Wave(Wave),
    Note(f32, f32),
    Chord(Vec<f32>, f32),
    Rest(f32),
    Repeat(u32, Vec<Command>),
}

struct Player {
    tempo: f32,
    volume: f32,
    wave: Wave,
    samples: Vec<f32>,
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() == 1 || args[1] == "--help" || args[1] == "-h" {
        print_help();
        return;
    }

    if args.len() > 3 {
        eprintln!("too many arguments\n");
        print_help();
        std::process::exit(1);
    }

    let input = Path::new(&args[1]);
    let output = if args.len() == 3 {
        PathBuf::from(&args[2])
    } else {
        input.with_extension("wav")
    };

    let same_place = match (fs::canonicalize(input), fs::canonicalize(&output)) {
        (Ok(a), Ok(b)) => a == b,
        _ => output == input,
    };
    if same_place {
        eprintln!("input and output need different file names");
        std::process::exit(1);
    }

    let source = fs::read_to_string(input).unwrap_or_else(|e| {
        eprintln!("could not read {}: {e}", input.display());
        std::process::exit(1);
    });

    let commands = parse(&source).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    let samples = play(&commands).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });

    write_wav(&output, &samples).unwrap_or_else(|e| {
        eprintln!("could not write {}: {e}", output.display());
        std::process::exit(1);
    });

    let seconds = samples.len() as f32 / SAMPLE_RATE as f32;
    println!("wrote {} ({seconds:.1} seconds)", output.display());
}

fn print_help() {
    println!("Sonus - a tiny language that makes wav files");
    println!();
    println!("usage: sonus <song.sonus> [output.wav]");
}

fn parse(source: &str) -> Result<Vec<Command>, String> {
    let mut lines = Vec::new();

    for (number, original) in source.lines().enumerate() {
        let line = original.split("//").next().unwrap().trim();
        if !line.is_empty() && !line.starts_with('#') {
            lines.push((number + 1, line));
        }
    }

    let mut at = 0;
    let commands = parse_block(&lines, &mut at, None)?;
    if commands.is_empty() {
        return Err("the song is empty".to_string());
    }
    Ok(commands)
}

fn parse_block(
    lines: &[(usize, &str)],
    at: &mut usize,
    repeat_line: Option<usize>,
) -> Result<Vec<Command>, String> {
    let mut commands = Vec::new();

    while *at < lines.len() {
        let (line_number, line) = lines[*at];
        *at += 1;
        let words: Vec<&str> = line.split_whitespace().collect();

        let command = match words[0] {
            "tempo" => {
                need_words(&words, 2, line_number)?;
                Command::Tempo(number(words[1], "tempo", line_number, false)?)
            }
            "volume" => {
                need_words(&words, 2, line_number)?;
                let value = number(words[1], "volume", line_number, true)?;
                if value > 1.0 {
                    return Err(format!("line {line_number}: volume must be from 0 to 1"));
                }
                Command::Volume(value)
            }
            "wave" => {
                need_words(&words, 2, line_number)?;
                let wave = match words[1] {
                    "sine" => Wave::Sine,
                    "square" => Wave::Square,
                    "triangle" => Wave::Triangle,
                    "saw" => Wave::Saw,
                    _ => {
                        return Err(format!(
                            "line {line_number}: wave must be sine, square, triangle, or saw"
                        ));
                    }
                };
                Command::Wave(wave)
            }
            "note" => {
                need_words(&words, 3, line_number)?;
                let pitch =
                    note_frequency(words[1]).map_err(|e| format!("line {line_number}: {e}"))?;
                let beats = number(words[2], "note length", line_number, false)?;
                Command::Note(pitch, beats)
            }
            "chord" => {
                if words.len() < 3 {
                    return Err(format!(
                        "line {line_number}: chord needs notes and a length"
                    ));
                }
                let beats = number(words[words.len() - 1], "chord length", line_number, false)?;
                let mut pitches = Vec::new();
                for word in &words[1..words.len() - 1] {
                    pitches.push(
                        note_frequency(word).map_err(|e| format!("line {line_number}: {e}"))?,
                    );
                }
                Command::Chord(pitches, beats)
            }
            "rest" => {
                need_words(&words, 2, line_number)?;
                Command::Rest(number(words[1], "rest length", line_number, false)?)
            }
            "repeat" => {
                need_words(&words, 2, line_number)?;
                let count = words[1].parse::<u32>().map_err(|_| {
                    format!("line {line_number}: repeat count must be a whole number")
                })?;
                if count == 0 || count > 1000 {
                    return Err(format!(
                        "line {line_number}: repeat count must be from 1 to 1000"
                    ));
                }
                let body = parse_block(lines, at, Some(line_number))?;
                if body.is_empty() {
                    return Err(format!("line {line_number}: repeat block is empty"));
                }
                Command::Repeat(count, body)
            }
            "end" => {
                if words.len() != 1 {
                    return Err(format!("line {line_number}: end takes no arguments"));
                }
                if repeat_line.is_some() {
                    return Ok(commands);
                }
                return Err(format!("line {line_number}: end without a repeat"));
            }
            other => return Err(format!("line {line_number}: unknown command '{other}'")),
        };

        commands.push(command);
    }

    if let Some(line) = repeat_line {
        Err(format!("line {line}: repeat has no matching 'end'"))
    } else {
        Ok(commands)
    }
}

fn need_words(words: &[&str], wanted: usize, line: usize) -> Result<(), String> {
    if words.len() != wanted {
        Err(format!("line {line}: wrong number of arguments"))
    } else {
        Ok(())
    }
}

fn number(text: &str, name: &str, line: usize, allow_zero: bool) -> Result<f32, String> {
    let value = text
        .parse::<f32>()
        .map_err(|_| format!("line {line}: {name} must be a number"))?;

    if !value.is_finite() || value < 0.0 || (!allow_zero && value == 0.0) {
        let rule = if allow_zero {
            "must be zero or more"
        } else {
            "must be positive"
        };
        Err(format!("line {line}: {name} {rule}"))
    } else {
        Ok(value)
    }
}

fn note_frequency(note: &str) -> Result<f32, String> {
    let bytes = note.as_bytes();
    if bytes.len() < 2 || bytes.len() > 3 {
        return Err(format!("bad note '{note}'"));
    }

    let letter = bytes[0] as char;
    let mut semitone = match letter.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return Err(format!("bad note '{note}'")),
    };

    let octave_at = bytes.len() - 1;
    if bytes.len() == 3 {
        match bytes[1] as char {
            '#' => semitone += 1,
            'b' => semitone -= 1,
            _ => return Err(format!("bad note '{note}'")),
        }
    }

    let octave = (bytes[octave_at] as char)
        .to_digit(10)
        .ok_or_else(|| format!("bad note '{note}'"))? as i32;
    let midi = (octave + 1) * 12 + semitone;
    if !(0..=127).contains(&midi) {
        return Err(format!("note '{note}' is out of range"));
    }

    Ok(440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0))
}

fn play(commands: &[Command]) -> Result<Vec<f32>, String> {
    let mut player = Player {
        tempo: 120.0,
        volume: 0.35,
        wave: Wave::Sine,
        samples: Vec::new(),
    };

    run_commands(commands, &mut player)?;
    if player.samples.is_empty() {
        return Err("the song did not make any sound or rests".to_string());
    }
    Ok(player.samples)
}

fn run_commands(commands: &[Command], player: &mut Player) -> Result<(), String> {
    for command in commands {
        match command {
            Command::Tempo(value) => player.tempo = *value,
            Command::Volume(value) => player.volume = *value,
            Command::Wave(value) => player.wave = *value,
            Command::Note(pitch, beats) => add_sound(player, &[*pitch], *beats)?,
            Command::Chord(pitches, beats) => add_sound(player, pitches, *beats)?,
            Command::Rest(beats) => add_sound(player, &[], *beats)?,
            Command::Repeat(count, body) => {
                for _ in 0..*count {
                    run_commands(body, player)?;
                }
            }
        }
    }
    Ok(())
}

fn add_sound(player: &mut Player, pitches: &[f32], beats: f32) -> Result<(), String> {
    let seconds = beats * 60.0 / player.tempo;
    let count = (seconds * SAMPLE_RATE as f32).round() as usize;

    // This is mostly here to catch typos before they eat all the computer's memory.
    if count > SAMPLE_RATE as usize * 60 * 10 {
        return Err("one note or rest cannot be longer than 10 minutes".to_string());
    }

    let new_len = player
        .samples
        .len()
        .checked_add(count)
        .ok_or_else(|| "the song is too long".to_string())?;
    if new_len > SAMPLE_RATE as usize * 60 * 30 {
        return Err("the whole song cannot be longer than 30 minutes".to_string());
    }

    if pitches.is_empty() {
        player.samples.resize(new_len, 0.0);
        return Ok(());
    }

    let attack = (SAMPLE_RATE as f32 * 0.008) as usize;
    let release = (SAMPLE_RATE as f32 * 0.025) as usize;

    for i in 0..count {
        let time = i as f64 / SAMPLE_RATE as f64;
        let mut sample = 0.0;

        for pitch in pitches {
            let phase = (time * *pitch as f64).fract() as f32;
            sample += match player.wave {
                Wave::Sine => (TAU * phase).sin(),
                Wave::Square => {
                    if phase < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Saw => 2.0 * phase - 1.0,
            };
        }

        sample /= pitches.len() as f32;
        let fade_in = if attack == 0 {
            1.0
        } else {
            i as f32 / attack as f32
        };
        let left = count - i - 1;
        let fade_out = if release == 0 {
            1.0
        } else {
            left as f32 / release as f32
        };
        let envelope = fade_in.min(fade_out).min(1.0);
        player.samples.push(sample * player.volume * envelope);
    }

    Ok(())
}

fn write_wav(path: &Path, samples: &[f32]) -> std::io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);
    let data_size = samples.len() as u32 * 2;

    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data_size).to_le_bytes())?;
    file.write_all(b"WAVE")?;
    file.write_all(b"fmt ")?;
    file.write_all(&16_u32.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&1_u16.to_le_bytes())?;
    file.write_all(&SAMPLE_RATE.to_le_bytes())?;
    file.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    file.write_all(&2_u16.to_le_bytes())?;
    file.write_all(&16_u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_size.to_le_bytes())?;

    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        file.write_all(&value.to_le_bytes())?;
    }

    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_tuned() {
        assert!((note_frequency("A4").unwrap() - 440.0).abs() < 0.01);
        assert!((note_frequency("C4").unwrap() - 261.63).abs() < 0.02);
        assert_eq!(note_frequency("C#4"), note_frequency("Db4"));
    }

    #[test]
    fn parses_nested_repeats() {
        let song = "repeat 2\nnote C4 1\nrepeat 3\nrest .5\nend\nend";
        let commands = parse(song).unwrap();
        assert!(matches!(&commands[0], Command::Repeat(2, _)));
    }

    #[test]
    fn half_second_note_has_the_right_size() {
        let commands = parse("tempo 120\nnote A4 1").unwrap();
        assert_eq!(play(&commands).unwrap().len(), 22_050);
    }

    #[test]
    fn repeats_have_the_right_length() {
        let song = "tempo 120\nrepeat 2\nnote A4 1\nrepeat 3\nrest .5\nend\nend";
        let commands = parse(song).unwrap();
        assert_eq!(play(&commands).unwrap().len(), 110_250);
    }

    #[test]
    fn reports_the_line_with_a_bad_note() {
        let error = parse("tempo 100\nnote H4 1").unwrap_err();
        assert!(error.starts_with("line 2:"));
    }
}
