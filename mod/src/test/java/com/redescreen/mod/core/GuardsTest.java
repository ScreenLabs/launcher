package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class GuardsTest {

    @Test
    void one_failure_turns_off_only_that_feature_and_is_told_once() {
        Guards guards = new Guards();
        assertTrue(guards.fail(Feature.HUD, "desenhar", new RuntimeException("x")));
        assertFalse(guards.fail(Feature.HUD, "desenhar", new RuntimeException("y")));
        assertFalse(guards.active(Feature.HUD));
        assertTrue(guards.active(Feature.ZOOM));
    }
}
