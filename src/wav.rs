//! Check the PCM contract used by StemBatch and VoiceFollowing.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavInfo {
    pub frames: u64,
    pub sample_rate: u32,
    pub channels: u16,
}

pub fn inspect<R: Read + Seek>(reader: &mut R) -> Result<WavInfo, String> {
    let length = reader
        .seek(SeekFrom::End(0))
        .map_err(|error| error.to_string())?;
    reader
        .seek(SeekFrom::Start(0))
        .map_err(|error| error.to_string())?;
    if length < 44 {
        return Err("WAV troppo corto".into());
    }
    let mut header = [0u8; 12];
    reader
        .read_exact(&mut header)
        .map_err(|error| error.to_string())?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Err("Contenitore WAV RIFF non valido".into());
    }
    let riff_end = u32::from_le_bytes(header[4..8].try_into().unwrap()) as u64 + 8;
    if riff_end > length || riff_end < 44 {
        return Err("Dimensione RIFF non valida".into());
    }
    let mut format = None;
    let mut data_bytes = None;
    while reader
        .stream_position()
        .map_err(|error| error.to_string())?
        + 8
        <= riff_end
    {
        let mut chunk = [0u8; 8];
        reader
            .read_exact(&mut chunk)
            .map_err(|error| error.to_string())?;
        let size = u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as u64;
        let start = reader
            .stream_position()
            .map_err(|error| error.to_string())?;
        let end = start.checked_add(size).ok_or("Chunk WAV troppo grande")?;
        if end > riff_end {
            return Err("Chunk WAV oltre RIFF".into());
        }
        if &chunk[..4] == b"fmt " {
            if size < 16 {
                return Err("Formato WAV incompleto".into());
            }
            let mut fields = [0u8; 16];
            reader
                .read_exact(&mut fields)
                .map_err(|error| error.to_string())?;
            let codec = u16::from_le_bytes(fields[0..2].try_into().unwrap());
            let channels = u16::from_le_bytes(fields[2..4].try_into().unwrap());
            let sample_rate = u32::from_le_bytes(fields[4..8].try_into().unwrap());
            let byte_rate = u32::from_le_bytes(fields[8..12].try_into().unwrap());
            let block_align = u16::from_le_bytes(fields[12..14].try_into().unwrap());
            let bits = u16::from_le_bytes(fields[14..16].try_into().unwrap());
            if (codec, channels, sample_rate, byte_rate, block_align, bits)
                != (1, 2, 44_100, 176_400, 4, 16)
            {
                return Err("WAV non compatibile: richiesto PCM16 stereo 44,1 kHz".into());
            }
            format = Some((sample_rate, channels));
        } else if &chunk[..4] == b"data" {
            data_bytes = Some(size);
        }
        let padded = end + (size & 1);
        if padded > riff_end {
            return Err("Padding WAV oltre RIFF".into());
        }
        reader
            .seek(SeekFrom::Start(padded))
            .map_err(|error| error.to_string())?;
    }
    let (sample_rate, channels) = format.ok_or("Formato WAV assente")?;
    let bytes = data_bytes.ok_or("Dati WAV assenti")?;
    if bytes == 0 || bytes % 4 != 0 {
        return Err("Campioni WAV vuoti o incompleti".into());
    }
    Ok(WavInfo {
        frames: bytes / 4,
        sample_rate,
        channels,
    })
}

pub fn aligned(original: WavInfo, stems: &[(&str, WavInfo)]) -> Result<(), String> {
    if stems.len() != 6 {
        return Err("Sono richiesti sei stem".into());
    }
    let mut names = std::collections::HashSet::new();
    for (name, stem) in stems {
        if !crate::job::STEMS.contains(name) || !names.insert(*name) {
            return Err(format!("Nome stem non valido o duplicato: {name}"));
        }
        if stem.frames != original.frames
            || stem.sample_rate != original.sample_rate
            || stem.channels != original.channels
        {
            return Err(format!("Campioni stem {name} diversi dal brano"));
        }
    }
    Ok(())
}

/// Verify an existing six-stem folder without modifying any file.
pub fn verify_folder(root: &Path, folder: &Path) -> Result<WavInfo, String> {
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let folder = folder.canonicalize().map_err(|error| error.to_string())?;
    if !folder.starts_with(&root) {
        return Err("Cartella WAV fuori dal progetto".into());
    }
    let read = |path: &Path| -> Result<WavInfo, String> {
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        if !path.starts_with(&root) {
            return Err("WAV fuori dal progetto".into());
        }
        let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
        inspect(&mut file)
    };
    let original = read(&folder.join("audio.wav"))?;
    let mut stems = Vec::with_capacity(6);
    for name in crate::job::STEMS {
        stems.push((
            name,
            read(&folder.join("stems").join(format!("{name}.wav")))?,
        ));
    }
    aligned(original, &stems)?;
    Ok(original)
}
