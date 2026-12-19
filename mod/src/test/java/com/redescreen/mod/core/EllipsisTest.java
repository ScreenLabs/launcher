package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.function.ToIntFunction;
import org.junit.jupiter.api.Test;

class EllipsisTest {

    /** Seis pixels por letra; um emoji (par substituto) conta como uma letra. */
    static final ToIntFunction<String> WIDTH = text -> text.codePointCount(0, text.length()) * 6;

    @Test
    void text_that_fits_is_untouched() {
        assertEquals("Bora jogar?", Ellipsis.fit("Bora jogar?", WIDTH, 66));
    }

    @Test
    void long_text_is_cut_with_an_ellipsis() {
        assertEquals("WWWWWWWWW…", Ellipsis.fit("WWWWWWWWWWWWWWWW", WIDTH, 60));
    }

    @Test
    void does_not_split_a_surrogate_pair() {
        String faces = "😀😀😀😀";
        assertEquals("😀😀…", Ellipsis.fit(faces, WIDTH, 18));
    }

    @Test
    void nothing_fits() {
        assertEquals("", Ellipsis.fit("WWWW", WIDTH, 3));
        assertEquals("…", Ellipsis.fit("WWWW", WIDTH, 6));
    }
}
