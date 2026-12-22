package com.redescreen.mod.core.hud;

/** Os números do HUD escritos para ler de relance. */
public final class HudText {

    private static final int TICKS = 20;

    private static final String[] LEVELS = { "", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X" };

    private HudText() {
    }

    /** {@code 1:23}, com horas quando passa de uma; negativo é um efeito que não acaba. */
    public static String duration(int ticks) {
        if (ticks < 0) return "∞";

        int seconds = ticks / TICKS;
        int minutes = seconds / 60;
        int hours = minutes / 60;
        if (hours == 0) return minutes + ":" + two(seconds % 60);

        return hours + ":" + two(minutes % 60) + ":" + two(seconds % 60);
    }

    private static String two(int number) {
        return number < 10 ? "0" + number : "" + number;
    }

    /** O bloco em que o jogador está, como no F3. */
    public static String coords(double x, double y, double z) {
        return (long) Math.floor(x) + " " + (long) Math.floor(y) + " " + (long) Math.floor(z);
    }

    /** Quanto resta de um item, ou vazio se ele não gasta. Só chega a 0% quando quebra. */
    public static String durability(int damage, int max) {
        if (max <= 0) return "";

        int left = Math.max(0, max - damage);
        int percent = (int) (100L * left / max);

        return (left > 0 ? Math.max(1, percent) : 0) + "%";
    }

    /** O nível de um efeito; o primeiro não aparece, como no inventário. */
    public static String level(int amplifier) {
        if (amplifier < 0) return "";

        return amplifier < LEVELS.length ? LEVELS[amplifier] : "" + (amplifier + 1);
    }
}
