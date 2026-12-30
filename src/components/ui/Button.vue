<script lang="ts">
import { type VariantProps, cva } from "class-variance-authority";

const button = cva(
    "rounded-control inline-flex items-center justify-center gap-2 text-[13px] font-medium whitespace-nowrap transition-colors disabled:pointer-events-none disabled:opacity-50",
    {
        variants: {
            variant: {
                solid: "bg-ink text-bg hover:bg-white",
                outline: "border-line-2 text-ink hover:bg-panel-2 border",
                ghost: "text-mut hover:bg-panel-2 hover:text-ink",
                danger: "text-warn hover:bg-warn/10",
            },
            size: { md: "h-9 px-3.5", sm: "h-7 px-2.5 text-[12px]" },
        },
        defaultVariants: { variant: "solid", size: "md" },
    },
);
type ButtonProps = VariantProps<typeof button>;
</script>

<script setup lang="ts">
import { cn } from "@/lib/utils";

const props = defineProps<{
    variant?: ButtonProps["variant"];
    size?: ButtonProps["size"];
    type?: "button" | "submit";
}>();
</script>

<template>
    <button
        :type="props.type ?? 'button'"
        :class="cn(button({ variant: props.variant, size: props.size }))"
    >
        <slot />
    </button>
</template>
