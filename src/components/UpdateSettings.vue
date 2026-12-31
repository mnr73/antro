<script setup lang="ts">
import Button from "@/components/ui/Button.vue";
import { useUpdateStore } from "@/stores/update";

const updates = useUpdateStore();
const version = __APP_VERSION__;
</script>

<template>
    <div>
        <p class="text-mut mb-2">
            <template v-if="updates.version">Antro {{ updates.version }} is available.</template>
            <template v-else-if="updates.state === 'current'">
                Antro {{ version }} is the latest version.
            </template>
            <template v-else>You are running Antro {{ version }}.</template>
        </p>
        <Button
            v-if="updates.version"
            size="sm"
            :disabled="updates.state === 'installing'"
            @click="updates.install()"
        >
            {{
                updates.state === "installing"
                    ? updates.percent === null
                        ? "Installing…"
                        : `Downloading ${updates.percent}%`
                    : "Update and restart"
            }}
        </Button>
        <Button
            v-else
            variant="outline"
            size="sm"
            :disabled="updates.state === 'checking'"
            @click="updates.lookForUpdate()"
        >
            {{ updates.state === "checking" ? "Checking…" : "Check for updates" }}
        </Button>
        <p v-if="updates.error" role="alert" class="text-warn mt-2">{{ updates.error }}</p>
        <p class="text-faint mt-2 text-[12px]">
            Installing a .deb update asks for your password. Agents that are working keep going; the
            background core is replaced once they are idle.
        </p>
    </div>
</template>
