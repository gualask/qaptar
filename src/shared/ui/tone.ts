export type Tone = 'neutral' | 'info' | 'success' | 'warning' | 'danger';

type ToneSlot = 'fg' | 'bg' | 'border' | 'iconBg' | 'iconFg';

const TABLE: Record<Tone, Record<ToneSlot, string>> = {
    neutral: {
        fg: 'text-slate-300',
        bg: 'bg-slate-900/40',
        border: 'border-slate-800',
        iconBg: 'bg-slate-500/20',
        iconFg: 'text-slate-200',
    },
    info: {
        fg: 'text-sky-300',
        bg: 'bg-sky-500/10',
        border: 'border-sky-500/30',
        iconBg: 'bg-sky-500/20',
        iconFg: 'text-sky-200',
    },
    success: {
        fg: 'text-emerald-300',
        bg: 'bg-emerald-500/10',
        border: 'border-emerald-400/30',
        iconBg: 'bg-emerald-500/20',
        iconFg: 'text-emerald-200',
    },
    warning: {
        fg: 'text-amber-200',
        bg: 'bg-amber-500/10',
        border: 'border-amber-500/40',
        iconBg: 'bg-amber-500/20',
        iconFg: 'text-amber-200',
    },
    danger: {
        fg: 'text-rose-300',
        bg: 'bg-rose-500/10',
        border: 'border-rose-500/40',
        iconBg: 'bg-rose-500/20',
        iconFg: 'text-rose-200',
    },
};

export function toneClass(tone: Tone, slot: ToneSlot): string {
    return TABLE[tone][slot];
}

export function toneClasses(tone: Tone, slots: ToneSlot[]): string {
    return slots.map((s) => TABLE[tone][s]).join(' ');
}
