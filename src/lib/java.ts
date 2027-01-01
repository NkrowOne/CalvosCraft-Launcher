/**
 * Lo que se le dice a Java sobre la memoria del juego. Casi todo lo que el juego guarda vive mucho tiempo: pasa a su sitio
 * definitivo en la segunda limpieza, y no en la decimoquinta, y cada limpieza es más pequeña. Las paradas de más de un
 * fotograma bajan casi a la mitad. SweeperThreshold y MetaspaceSize evitan una limpieza larga que Java empezaba por su
 * cuenta al poco de entrar en la ciudad. La última opción es por si un Java futuro no tiene alguna de estas.
 */
export const JAVA_OPTIONS =
  '-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=40 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=15 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:MaxTenuringThreshold=2 -XX:-G1UseAdaptiveIHOP -XX:InitiatingHeapOccupancyPercent=55 -XX:ReservedCodeCacheSize=400M -XX:SweeperThreshold=50 -XX:MetaspaceSize=512M -XX:+PerfDisableSharedMem -XX:+IgnoreUnrecognizedVMOptions';

/** Las que el programa pone hasta la versión 1.6.0 (`config.rs`), guardadas en cada equipo. */
const FIRST_OPTIONS =
  '-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20';

/** El launcher no permite editarlas: si son las primeras, nadie las ha elegido. Se guardan al pulsar «Jugar». */
export const renewJavaOptions = <T extends { jvm_args: string }>(settings: T): T =>
  settings.jvm_args === FIRST_OPTIONS ? { ...settings, jvm_args: JAVA_OPTIONS } : settings;
