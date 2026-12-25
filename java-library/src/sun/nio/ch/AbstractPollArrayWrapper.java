/*
 * Copyright (c) 2001, 2012, Oracle and/or its affiliates. All rights reserved.
 * DO NOT ALTER OR REMOVE COPYRIGHT NOTICES OR THIS FILE HEADER.
 *
 * This code is free software; you can redistribute it and/or modify it
 * under the terms of the GNU General Public License version 2 only, as
 * published by the Free Software Foundation.  Oracle designates this
 * particular file as subject to the "Classpath" exception as provided
 * by Oracle in the LICENSE file that accompanied this code.
 *
 * This code is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License
 * version 2 for more details (a copy is included in the LICENSE file that
 * accompanied this code).
 *
 * You should have received a copy of the GNU General Public License version
 * 2 along with this work; if not, write to the Free Software Foundation,
 * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
 *
 * Please contact Oracle, 500 Oracle Parkway, Redwood Shores, CA 94065 USA
 * or visit www.oracle.com if you need additional information or have any
 * questions.
 */

// Changed by the Aesop Fenestra project, December 2026 (last change 25 December 2026): the engine has no raw memory, so the poll entries are Java arrays instead of a native array of pollfd structs.

package sun.nio.ch;


/**
 * Manipulates an array of poll entries: descriptor, requested events and
 * returned events.
 */

public abstract class AbstractPollArrayWrapper {

    // The poll entries
    protected int[] descriptors;
    protected short[] events;
    protected short[] revents;

    // Number of valid entries in the arrays
    protected int totalChannels = 0;

    // Access methods for the entries
    int getEventOps(int i) {
        return events[i];
    }

    int getReventOps(int i) {
        return revents[i];
    }

    int getDescriptor(int i) {
        return descriptors[i];
    }

    void putEventOps(int i, int event) {
        events[i] = (short)event;
    }

    void putReventOps(int i, int revent) {
        revents[i] = (short)revent;
    }

    void putDescriptor(int i, int fd) {
        descriptors[i] = fd;
    }

}
