/*
 * Copyright (C) 2023 The Android Open Source Project
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *      http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

// Changed by the Aesop Fenestra project, December 2026 (last change 24 December 2026): of() is Class.getRecordComponents0(), because Class is not part of the library.

package libcore.reflect;

import dalvik.annotation.Signature;

import libcore.util.EmptyArray;

import java.lang.annotation.Annotation;
import java.lang.reflect.RecordComponent;

/**
 * Mirror of the data structure specified in {@link dalvik.annotation.Record}. But annotation type
 * isn't allowed to have a 2D array element, but it's stored in the .dex format. This is regular
 * class created to store the annotation elements consumed internally by libcore.
 *
 * Please see {@link dalvik.annotation.Record} for detailed javadoc for each element.
 */
public final class RecordComponents {

    /**
     * VISIBILITY_RUNTIME value.
     * See https://source.android.com/docs/core/runtime/dex-format#visibility
     */
    private static final byte DEX_ANNOTATION_VISIBILITY_RUNTIME = 1;

    private final Class<?> declaringClass;

    private final String[] componentNames;
    private final Class<?>[] componentTypes;
    private final Signature[] componentSignatures;
    private byte[][] componentAnnotationVisibilities;
    private Annotation[][] componentAnnotations;

    /**
     * Created an empty instance and the fields will be filled by the ART runtime.
     */
    public RecordComponents(Class<?> declaringClass) {
        this.declaringClass = declaringClass;
        componentNames = readElement("componentNames", String[].class);
        componentTypes = readElement("componentTypes", Class[].class);
        componentSignatures = readElement("componentSignatures", Signature[].class);
    }

    public static RecordComponent[] of(Class<?> declaringClass) {
        RecordComponents libcoreComponents = new RecordComponents(declaringClass);

        // Every component should have a type and a name.
        String[] names = libcoreComponents.getNames();
        Class<?>[] types = libcoreComponents.getTypes();
        if (names == null || types == null) {
            // Return non-null array as per getRecordComponent() javadoc if isRecord()
            // returns true.
            return new RecordComponent[0];
        }

        // class_linker.cc should verify that names and types have the same length, or otherwise,
        // the class isn't loaded.
        int size = Math.min(names.length, types.length);
        RecordComponent[] components = new RecordComponent[size];
        for (int i = 0; i < size; i++) {
            String name = names[i];
            Class<?> type = types[i];
            components[i] = new RecordComponent(declaringClass, name, type, libcoreComponents, i);
        }
        return components;
    }

    private <T> T[] readElement(String name, Class<T[]> array_class) {
        return declaringClass.getRecordAnnotationElement(name, array_class);
    }

    public String[] getNames() {
        return componentNames;
    }

    public Class<?>[] getTypes() {
        return componentTypes;
    }

    /**
     * @return null if no signature is found.
     */
    public String getGenericSignature(int index) {
        Signature signature = null;
        if (componentSignatures != null && index >= 0 && index < componentSignatures.length) {
            signature = componentSignatures[index];
        }
        if (signature == null) {
            return null;
        }
        StringBuilder result = new StringBuilder();
        for (String s : signature.value()) {
            result.append(s);
        }
        return result.toString();
    }

    /**
     * Return all annotations visible at runtime.
     *
     * @param index Component index
     */
    public Annotation[] getVisibleAnnotations(int index) {
        synchronized (this) {
            if (componentAnnotations == null) {
                Annotation[][] allAnnotations = readElement("componentAnnotations",
                        Annotation[][].class);
                byte[][] allVisibilities = readElement("componentAnnotationVisibilities",
                        byte[][].class);
                if (allAnnotations == null) {
                    allAnnotations = new Annotation[0][];
                }
                if (allVisibilities == null) {
                    allVisibilities = new byte[0][];
                }
                componentAnnotationVisibilities = allVisibilities;
                componentAnnotations = allAnnotations;
            }
        }
        Annotation[][] allAnnotations = componentAnnotations;
        byte[][] allVisibilities = componentAnnotationVisibilities;

        if (index < 0 || index >= allAnnotations.length || allAnnotations[index] == null) {
            return EmptyArray.ANNOTATION;
        }

        Annotation[] annotations = allAnnotations[index];
        int size = annotations.length;
        if (size == 0) {
            return annotations;
        }
        byte[] visibilities = index < allVisibilities.length ? allVisibilities[index] : null;
        if (visibilities == null) {
            return EmptyArray.ANNOTATION;
        }

        int minSize = Math.min(visibilities.length, size);
        int visibleAnnotationsSize = 0;
        for (int i = 0; i < minSize; i++) {
            if (visibilities[i] == DEX_ANNOTATION_VISIBILITY_RUNTIME) {
                visibleAnnotationsSize++;
            }
        }

        // In most cases, component has no invisible annotations and return all annotations here.
        if (visibleAnnotationsSize == size) {
            return annotations;
        }

        // slow path
        Annotation[] visibleAnnotations = new Annotation[visibleAnnotationsSize];
        int j = 0;
        for (int i = 0; i < minSize; i++) {
            if (visibilities[i] == DEX_ANNOTATION_VISIBILITY_RUNTIME) {
                visibleAnnotations[j] = annotations[i];
                j++;
            }
        }
        return visibleAnnotations;
    }
}
