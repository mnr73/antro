import { useStorage } from "@vueuse/core";
import { defineStore } from "pinia";
import { computed, ref } from "vue";

import { connectMachine, errorMessage } from "@/lib/ipc";

export interface Machine {
    name: string;
    /** As `ssh` takes it: an alias, `user@host` or `ssh://user@host:port`. */
    destination: string;
}

/**
 * The servers this window knows, and the one it is looking at. Kept in the window: it is how
 * to reach a core, so it cannot live in one.
 */
export const useMachinesStore = defineStore("machines", () => {
    const machines = useStorage<Machine[]>("antro.machines", []);
    /** Destination of the machine in use; empty for this computer. */
    const active = useStorage("antro.machine", "");
    const connecting = ref<string | null>(null);
    const error = ref<string | null>(sessionStorage.getItem("antro.machine.error"));
    const current = computed(() => machines.value.find((m) => m.destination === active.value));

    /** Every store holds one machine's data, so switching starts the window afresh. */
    async function use(destination: string) {
        connecting.value = destination;
        error.value = null;
        sessionStorage.removeItem("antro.machine.error");
        try {
            await connectMachine(destination || null);
            active.value = destination;
            location.reload();
        } catch (err) {
            error.value = errorMessage(err);
            connecting.value = null;
        }
    }

    /** At startup, before anything is loaded. Falls back to this computer. */
    async function restore() {
        if (!active.value) return connectMachine(null).catch(() => {});
        try {
            await connectMachine(active.value);
        } catch (err) {
            const name = current.value?.name ?? active.value;
            error.value = `Could not reach ${name}: ${errorMessage(err)}`;
            sessionStorage.setItem("antro.machine.error", error.value);
            active.value = "";
        }
    }

    function add(machine: Machine) {
        const destination = machine.destination.trim();
        if (machines.value.some((m) => m.destination === destination)) {
            throw new Error("That server is already in the list.");
        }
        machines.value.push({ name: machine.name.trim() || destination, destination });
    }
    function remove(destination: string) {
        machines.value = machines.value.filter((m) => m.destination !== destination);
    }

    return { machines, active, current, connecting, error, use, restore, add, remove };
});
