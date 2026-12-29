package com.example.größe;

import java.util.*;

/** Every kind of Java declaration. */
@Service("é")
@Deprecated
public abstract class Sample<K extends Comparable<K> & Cloneable, V> extends Base<K>
    implements First, Second<V> {
  private static final int LIMIT = 3, OTHERS[] = {1};

  @Inject(name = "größe", required = false)
  protected Map<String, List<int[]>> index;

  boolean plain;

  static {
    class InBlock {}
  }

  public Sample(int size) {
    super(size);
  }

  @Override
  public static synchronized <T extends Foo> List<T> get(
      final String key, @NonNull int[] counts, long... rest)
      throws IOException, java.sql.SQLException {
    class Local {
      int inside;
    }
    int local = 1;
    return null;
  }

  abstract void none();

  /* é */ byte old()[] {
    return null;
  }

  Runnable task =
      new Runnable() {
        public void run() {}
      };
  Runner nested =
      new Runner(
          new Task() {
            void step() {}
          }) {
        void stop() {}
      };
  Object token = new TypeToken<List<String>>() {};

  interface Shape {
    double AREA = 1;

    double area();

    default void draw() {}
  }

  enum Colour implements Shape {
    RED,
    @Old
    GREEN(1) {
      public double area() {
        return 1;
      }
    };
    int code;

    Colour() {}
  }

  record Point(int x, String... labels) {
    Point {}

    static int count;
  }

  @interface Marker {
    String value() default "x";

    int[] sizes();
  }

  static non-sealed class Open extends Closed {}
}
