package com.redescreen.mod.dev;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * O que as variáveis de ambiente de desenvolvimento pedem. Sem nenhuma delas o
 * mod não faz nada de diferente.
 *
 * @param shot      onde gravar uma captura do menu antes de fechar o jogo, ou {@code null}
 * @param window    tamanho de janela e escala de GUI para a captura, ou {@code null}
 * @param breakMenu o menu falha de propósito, para provar a volta ao menu do jogo
 * @param server    endereço que entra no lugar do servidor do {@code screen.json}, ou {@code null}
 * @param clicks    cliques (em pixels de GUI) dados antes da captura, um a um, na ordem
 * @param returning antes do primeiro clique, finge que o jogador acabou de sair do servidor do Screen
 */
public record DevOptions(String shot, Window window, boolean breakMenu, String server, List<Click> clicks, boolean returning) {

    public record Window(int width, int height, int scale) {
    }

    public record Click(int x, int y) {
    }

    private static final int MAX_CLICK = 10_000;

    private static final Pattern WINDOW = Pattern.compile("(\\d{1,5})x(\\d{1,5})@(\\d)");

    public static DevOptions from(Map<String, String> env) {
        String shot = env.get("SCREEN_MOD_SHOT");
        if (shot != null && shot.isBlank()) shot = null;

        String window = env.get("SCREEN_MOD_WINDOW");

        String server = env.get("SCREEN_MOD_SERVER");
        server = server == null || server.isBlank() ? null : server.trim();

        String clicks = env.get("SCREEN_MOD_CLICK");

        return new DevOptions(shot, window == null ? null : parseWindow(window), "1".equals(env.get("SCREEN_MOD_BREAK")), server,
                clicks == null ? List.of() : parseClicks(clicks), "1".equals(env.get("SCREEN_MOD_RETURNING")));
    }

    /** {@code "<largura>x<altura>@<escala>"}; qualquer outra coisa é {@code null}. */
    public static Window parseWindow(String text) {
        Matcher matcher = WINDOW.matcher(text.trim());
        if (!matcher.matches()) return null;

        int width = Integer.parseInt(matcher.group(1));
        int height = Integer.parseInt(matcher.group(2));
        int scale = Integer.parseInt(matcher.group(3));
        if (width < 320 || width > 7680 || height < 240 || height > 7680 || scale < 1 || scale > 8) return null;

        return new Window(width, height, scale);
    }

    /** {@code "<x>,<y>;<x>,<y>"}. Um pedaço errado e a lista inteira é ignorada. */
    public static List<Click> parseClicks(String text) {
        List<Click> clicks = new ArrayList<>();

        for (String part : text.split(";", -1)) {
            String[] pair = part.trim().split(",", -1);
            if (pair.length != 2) return List.of();

            try {
                int x = Integer.parseInt(pair[0].trim());
                int y = Integer.parseInt(pair[1].trim());
                if (x < 0 || y < 0 || x > MAX_CLICK || y > MAX_CLICK) return List.of();

                clicks.add(new Click(x, y));
            } catch (NumberFormatException error) {
                return List.of();
            }
        }

        return List.copyOf(clicks);
    }
}
