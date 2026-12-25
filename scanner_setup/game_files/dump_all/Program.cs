using LostArk.Archive.Core.Archives;

// Decrypts every entry of the given .lpk archives, keeping paths: dump_all <game EFGame folder> <output folder> <archive>...
var game = args[0];
var output = args[1];
var missed = 0;
foreach (var name in args.Skip(2))
{
    var archive = Path.Combine(game, name);
    var result = ArchiveInspector.Inspect(archive);
    int ok = 0, failed = 0;
    Parallel.ForEach(result.Entries, new ParallelOptions { MaxDegreeOfParallelism = 8 }, entry =>
    {
        if (!ArchiveExtractor.TryExtractEntry(archive, result.Format, entry, out var data, out _, out _, out _))
        {
            Interlocked.Increment(ref failed);
            Console.WriteLine($"FAILED {entry.FullPath}");
            return;
        }
        var path = Path.Combine(output, Path.GetFileNameWithoutExtension(name), entry.FullPath.Replace('\\', '/').TrimStart('/'));
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllBytes(path, data);
        Interlocked.Increment(ref ok);
    });
    Console.WriteLine($"{name}: {ok} written, {failed} failed");
    missed += failed;
}
return missed == 0 ? 0 : 1;
