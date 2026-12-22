package com.redescreen.mod.core;

/** Os ícones do Péricles, em pixel art: cada letra é um pixel de GUI. */
public enum Icon {
    SWORD(
            ".........kkk",
            "........kwek",
            ".......kwebk",
            "......kwebk.",
            ".....kwebk..",
            "kk..kwebk...",
            "kokkwebk....",
            ".kokebk.....",
            "..kokk......",
            ".ktkok......",
            "ktk.kok.....",
            "kk...kk....."),
    WORLD(
            "....kkkk....",
            "..kknnnnkk..",
            "kknnnnnnnnkk",
            "kmnnnnnnnnmk",
            "kmmmnnnnmmmk",
            "kcmmmmmmmmtk",
            "kcccmmmmtttk",
            "kccccctttttk",
            "kccccctttttk",
            "kkccccttttkk",
            "..kkccttkk..",
            "....kkkk...."),
    GLOBE(
            "....kkkk....",
            "..kkbbbbkk..",
            ".kbnnbbbbbk.",
            ".knnnnbbnbk.",
            "kbnnnnbnnnbk",
            "kbbnnbbbnnbk",
            "kbbbnbbbbbbk",
            "kbbbnnnbbbbk",
            ".kbbnnnnbbk.",
            ".kbbbnnbbbk.",
            "..kkbnbbkk..",
            "....kkkk...."),
    SLIME(
            ".kkkkkkkkkk.",
            "kyyyyyyyyyyk",
            "kyooooooooyk",
            "kyottoottoyk",
            "kyotwootwoyk",
            "kyottoottoyk",
            "kyooooooooyk",
            "kyooottoooyk",
            "kyooooooooyk",
            "kyrrrooorryk",
            "kyyyyyyyyyyk",
            ".kkkkkkkkkk."),
    /** O mesmo slime sem cor e de olhos fechados: a bolinha de um interruptor desligado. */
    SLIME_OFF(
            ".kkkkkkkkkk.",
            "kggggggggggk",
            "kgddddddddgk",
            "kgddddddddgk",
            "kgdkkddkkdgk",
            "kgddddddddgk",
            "kgddddddddgk",
            "kgdddkkdddgk",
            "kgddddddddgk",
            "kgddddddddgk",
            "kggggggggggk",
            ".kkkkkkkkkk."),
    GEAR(
            "....kkkk....",
            ".kkkgwwgkkk.",
            ".kgwggggwgk.",
            ".kwggggggdk.",
            "kkggkkkkgdkk",
            "kwggk..kgddk",
            "kgggk..kgddk",
            "kkggkkkkgdkk",
            ".kgggggggdk.",
            ".kgdggggddk.",
            ".kkkdddgkkk.",
            "....kkkk...."),
    DOOR(
            "..kkkkkkkk..",
            "..kcccccck..",
            "..kceeceek..",
            "..kceeceek..",
            "..kcccccck..",
            "..kcttcttk..",
            "..kcttcttk..",
            "..kcccccyk..",
            "..kcttcttk..",
            "..kcttcttk..",
            "..kcccccck..",
            "..kkkkkkkk.."),
    HUD(
            "............",
            "kkkkkkkkkkkk",
            "kbbbbbbbbbbk",
            "kbwwwbbbbbbk",
            "kbbbbbbbbbbk",
            "kbwwwwbbbbbk",
            "kebbbbbbbbek",
            "kmnnnnnnnnmk",
            "kmmmmmmmmmmk",
            "kkkkkkkkkkkk",
            "....kggk....",
            "...kkkkkk..."),
    ZOOM(
            "...kkkk.....",
            ".kkeeeekk...",
            ".keweeeek...",
            "kewweeeeek..",
            "keweeeeeek..",
            "keeeeeeeek..",
            "keeeeeeebk..",
            ".keeeeebk...",
            ".kkeebbkok..",
            "...kkkkkook.",
            "........kook",
            ".........kk."),
    BELL(
            ".....kk.....",
            "....kyyk....",
            "...kyyook...",
            "..kyywoook..",
            "..kywooook..",
            "..kywooook..",
            "..kyoooork..",
            ".kyoooooork.",
            "kyoooooooork",
            "kkkkkkkkkkkk",
            "....kook....",
            ".....kk....."),
    COMPASS(
            "....kkkk....",
            "..kkggggkk..",
            ".kgdddddrgk.",
            ".kgddddrdgk.",
            "kgddddrrddgk",
            "kgdddrrdddgk",
            "kgdddwwdddgk",
            "kgddwwddddgk",
            ".kgdwddddgk.",
            ".kgwdddddgk.",
            "..kkggggkk..",
            "....kkkk...."),
    KEYBOARD(
            "............",
            "............",
            "kkkkkkkkkkkk",
            "kggggggggggk",
            "kgwgwgwgwggk",
            "kggggggggggk",
            "kggwgwgwgwgk",
            "kggggggggggk",
            "kggwwwwwwggk",
            "kddddddddddk",
            "kkkkkkkkkkkk",
            "............"),
    PALETTE(
            "....kkkkk...",
            "..kkwwwwwkk.",
            ".kwwrrwwbbwk",
            ".kwwrrwwbbwk",
            "kwwwwwwwwwwk",
            "kwyywwwwwwwk",
            "kwyywwwkkkk.",
            "kwwwwwkk....",
            "kwwnnwwk....",
            ".kwnnwwwk...",
            "..kkwwwwk...",
            "....kkkk...."),
    CHECK(
            "......y",
            ".....yy",
            "y...yy.",
            "yy.yy..",
            ".yyy...",
            "..y....",
            ".......");

    private final String[] rows;

    Icon(String... rows) {
        this.rows = rows;
    }

    public int width() {
        return rows[0].length();
    }

    public int height() {
        return rows.length;
    }

    /** O desenho com cada pixel do tamanho de {@code pixel} pixels da imagem. */
    public Surface surface(int pixel) {
        int[] argb = new int[width() * height()];
        for (int i = 0; i < argb.length; i++) argb[i] = ink(rows[i / width()].charAt(i % width()));

        return Surface.of(width(), height(), argb).enlarged(pixel);
    }

    private static int ink(char letter) {
        return switch (letter) {
            case '.' -> 0;
            case 'k' -> 0xFF17110E;
            case 'w' -> 0xFFF4F4F6;
            case 'g' -> 0xFFA9A9B4;
            case 'd' -> 0xFF5F5F6B;
            case 'o' -> 0xFFFF9F1A;
            case 'y' -> 0xFFFFD24A;
            case 'r' -> 0xFFE8641C;
            case 'b' -> 0xFF3F8FE0;
            case 'e' -> 0xFFA6DCFF;
            case 'n' -> 0xFF6CC644;
            case 'm' -> 0xFF418C2C;
            case 'c' -> 0xFF9B6A3C;
            case 't' -> 0xFF6A4322;
            default -> throw new IllegalStateException("sem cor para " + letter);
        };
    }
}
