/**
 * Notification sounds. Built-in ones are synthesised, custom ones are files in the settings
 * folder. Web Audio is used so the content security policy needs no media exception.
 */
import { local } from "@/lib/local";
import type { AntroEvent } from "@/types/events";

export const SOUNDS = {
    done: { label: "Task finished", notes: [523, 784] },
    approval: { label: "Approval needed", notes: [880, 660, 880] },
    question: { label: "The agent asks a question", notes: [587, 740, 988] },
    error: { label: "Something failed", notes: [330, 220] },
} as const;

export type SoundKind = keyof typeof SOUNDS;

const key = (kind: SoundKind) => `antro.sound.${kind}`;
const MUTED = "antro.sound.muted";

export const isMuted = () => localStorage.getItem(MUTED) === "1";
export const setMuted = (muted: boolean) => localStorage.setItem(MUTED, muted ? "1" : "0");

/**
 * A barely audible noise and then a pause before every sound: a sleeping device may swallow
 * what comes first, and may not wake for plain silence.
 */
const WAKE = 0.3;
const WAKE_LEVEL = 0.001;
const PAUSE = 1;
/** Kept open after a sound, for what the device has buffered. */
const TAIL = 0.5;

/** Rejects, saving nothing, if the file cannot be decoded or is too large. */
export async function saveSound(kind: SoundKind, file: File) {
    const data = new Uint8Array(await file.arrayBuffer());
    // decoding needs no output device; it takes the buffer it is given
    await new OfflineAudioContext(1, 1, 44100).decodeAudioData(data.slice().buffer).catch(() => {
        throw new Error("This file could not be played. Try a WAV, MP3 or OGG file.");
    });
    await local.setSound(kind, file.name.split(".").pop() ?? "", data);
}

/** Older versions kept custom sounds in the window's storage; move them to files. */
export async function moveStoredSounds() {
    for (const kind of Object.keys(SOUNDS) as SoundKind[]) {
        const saved = localStorage.getItem(key(kind));
        if (!saved) continue;
        const { name, data } = JSON.parse(saved) as { name: string; data: string };
        const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        await local.setSound(kind, name.split(".").pop() ?? "", bytes);
        localStorage.removeItem(key(kind));
    }
}

/** Plays the wake-up noise and returns when the sound itself may start. */
function wake(out: AudioContext): number {
    const noise = out.createBuffer(1, Math.ceil(out.sampleRate * WAKE), out.sampleRate);
    const samples = noise.getChannelData(0);
    for (let i = 0; i < samples.length; i++) samples[i] = (Math.random() * 2 - 1) * WAKE_LEVEL;
    const source = out.createBufferSource();
    source.buffer = noise;
    source.connect(out.destination);
    source.start();
    return out.currentTime + WAKE + PAUSE;
}

/** Schedules the sound and returns when it ends, on the context's clock. */
async function schedule(kind: SoundKind, out: AudioContext): Promise<number> {
    // A file in the settings folder replaces the built-in sound. Without one, or if it cannot
    // be read, the built-in one plays.
    const custom = await local
        .readSound(kind)
        .then((data) => (data.byteLength ? out.decodeAudioData(data) : null))
        .catch(() => null);
    if (custom) {
        const source = out.createBufferSource();
        source.buffer = custom;
        source.connect(out.destination);
        const start = wake(out);
        source.start(start);
        return start + source.buffer.duration;
    }
    const first = wake(out);
    let end = 0;
    SOUNDS[kind].notes.forEach((frequency, i) => {
        const oscillator = out.createOscillator();
        const gain = out.createGain();
        const start = first + i * 0.14;
        end = start + 0.13;
        oscillator.frequency.value = frequency;
        gain.gain.setValueAtTime(0.18, start);
        gain.gain.exponentialRampToValueAtTime(0.001, end);
        oscillator.connect(gain).connect(out.destination);
        oscillator.start(start);
        oscillator.stop(end);
    });
    return end;
}

/**
 * The output is open only while a sound plays: an idle one still shows as "playing" to the
 * desktop, and stays on the device that was the default when it was opened.
 */
async function sound(kind: SoundKind, force: boolean) {
    if (!force && isMuted()) return;
    const out = new AudioContext();
    try {
        if (out.state === "suspended") await out.resume();
        const end = await schedule(kind, out);
        const left = end - out.currentTime + TAIL;
        await new Promise((done) => setTimeout(done, left * 1000));
    } finally {
        await out.close();
    }
}

/** `force` is for the test button. A sound that cannot play must never break the app. */
export function play(kind: SoundKind, { force = false } = {}) {
    sound(kind, force).catch((err) => console.warn("could not play a sound", err));
}

/**
 * Turns the event stream into moments worth a sound. There is no explicit "question" event,
 * so a turn whose last message ends with a question mark counts as one.
 */
export function soundPicker() {
    const busy = new Set<string>();
    const asking = new Set<string>();
    return (event: AntroEvent): SoundKind | null => {
        if (event.type === "permission.request") return "approval";
        if (event.type === "message.complete" && event.role === "assistant") {
            if (/[?؟][\s*_"'”»)]*$/.test(event.content)) asking.add(event.session_id);
            else asking.delete(event.session_id);
        }
        if (event.type !== "session.status") return null;
        const id = event.session_id;
        if (event.state === "running" || event.state === "waiting_approval") {
            if (!busy.has(id)) asking.delete(id);
            busy.add(id);
            return null;
        }
        const wasBusy = busy.delete(id);
        if (event.state === "failed") return "error";
        if (event.state !== "idle" || !wasBusy) return null;
        return asking.delete(id) ? "question" : "done";
    };
}
