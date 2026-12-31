#!/usr/bin/env perl

# Make data/cli.jsonl: the output of the ansifold command.
# usage: gen-cli.pl path/to/ANSI-Tools > data/cli.jsonl

use v5.26;
use warnings;
use utf8;
use Cwd qw(abs_path);
use Encode qw(decode_utf8 encode_utf8);
use File::Copy qw(copy);
use File::Temp qw(tempdir);
use JSON::PP;
use Text::ParseWords qw(shellwords);

my $tools = abs_path(shift(@ARGV) // die "usage: $0 path/to/ANSI-Tools\n");
my @lib = map "$tools/$_/lib", qw(App-ansifold Text-ANSI-Fold Text-ANSI-Fold-Util);
my $json = JSON::PP->new->ascii->canonical;
my $tmp = tempdir(CLEANUP => 1);

my %want = ('App::ansifold' => '1.43', 'Text::ANSI::Fold' => '2.47');
for my $m (sort keys %want) {
    my $v = `$^X @{[ map "-I$_", @lib ]} -M$m -e 'print $m->VERSION'`;
    $v eq $want{$m} or die "$m: version $want{$m} is required, not $v\n";
}
# 2.47 is also the version without 5bf1cc0: see gen-lib.pl
system($^X, map("-I$_", @lib), '-MText::ANSI::Fold=:constants', '-e',
       'exit(Text::ANSI::Fold->new(width => 3, linebreak => LINEBREAK_ALL, runin => 4,
	     text => "\e]8;;u\aabc:\e]8;;\a")->chops != 1)') == 0
    or die "Text::ANSI::Fold: 5bf1cc0 is required\n";
say $json->encode({ meta => { perl => sprintf('%vd', $^V), modules => \%want } });

##
## Options which the Rust version does not have, or has in another form
##
sub excluded {
    my $a = join ' ', @_;
    $a =~ /\\N\{|--run(?:[= ]|\z)|(?:\A| )-M|--debug|--splitwide=\S*[A-Z]{3}|--tab(?:head|space)[= ]\w\w/;
}

my %seen;
my $count = 0;

sub record {
    my($id, $args, $in) = @_;
    return if excluded(@$args) or $seen{$json->encode([ $args, $in ])}++;
    open my $fh, '>', "$tmp/in" or die;
    print $fh encode_utf8 $in;
    close $fh;
    my $pid = fork // die "fork: $!";
    if ($pid == 0) {
	open STDIN,  '<', "$tmp/in"  or die;
	open STDOUT, '>', "$tmp/out" or die;
	open STDERR, '>', "$tmp/err" or die;
	alarm 10;
	exec $^X, map("-I$_", @lib), "$tools/App-ansifold/script/ansifold", map encode_utf8($_), @$args;
	die;
    }
    waitpid $pid, 0;
    $? & 127 and die "@$args: died with signal\n";
    my $status = $? >> 8;
    my $out = do { local $/; open my $fh, '<', "$tmp/out" or die; <$fh> } // '';
    say $json->encode({
	id => sprintf('%s#%d', $id, ++$count), op => 'cli', args => $args, in => $in,
	# the usage is not the same when the command fails
	out => { status => $status, $status == 0 ? (stdout => decode_utf8 $out) : () },
    });
}

##
## The tests of App::ansifold, with t/Util.pm which writes the options
## and the input instead of running the command
##
mkdir "$tmp/t" or die;
copy($_, "$tmp/t/") or die for glob "$tools/App-ansifold/t/*.t $tools/App-ansifold/t/*.txt";
open my $util, '>', "$tmp/t/Util.pm" or die;
print $util <<'END';
use v5.26; use warnings; use JSON::PP; use Test::More; use Text::ParseWords qw(shellwords);
use open IO => ':utf8', ':std';
package Collect {
    sub setstdin { $_[0]{in} = $_[1] // ''; $_[0] }
    sub run {
	my $o = shift;
	open my $fh, '>>:raw', $ENV{COLLECT} or die;
	say $fh JSON::PP->new->ascii->canonical->encode([ $o->{args}, $o->{in} ]);
	bless { stdout => '', result => 0, args => $o->{args} }, 'Collect';
    }
    sub status { 0 } sub stdout { '' }
}
sub ansifold { bless { args => [ @_ ], in => '' }, 'Collect' }
sub test { my %a = @_; ansifold(shellwords $a{option})->setstdin($a{stdin})->run }
1;
END
close $util;

chdir $tmp or die;
for my $t (sort glob 't/*.t') {
    open my $fh, '<', $t or die;
    grep /t::Util/, <$fh> or next;
    local $ENV{COLLECT} = "$tmp/collect";
    unlink "$tmp/collect";
    # the tests fail, as there is no output
    system "$^X @{[ map qq(-I$_), @lib ]} $t > $tmp/log 2>&1";
    -s "$tmp/collect" or next;
    open my $c, '<', "$tmp/collect" or die;
    while (<$c>) {
	my($args, $in) = @{ $json->decode($_) };
	# a file is given from the standard input
	for (@$args) { -e or next; $in = decode_utf8 do { local $/; open my $f, '<', $_ or die; <$f> } // '' }
	record($t, [ grep { not -e } @$args ], $in);
    }
}

##
## Other cases
##
my $ja    = "吾輩は猫である。「名前（なまえ）」はまだ無い。どこで生れたかとんと見当がつかぬ。\n";
my $en    = "The quick brown fox jumps over the lazy dog, and (then) runs away.\n";
my $color = "\e[31mThe quick\e[m brown \e[1;44mfox 日本語\e[K jumps\e[m over\n";
my $para  = "First line of\nthe paragraph\n日本語の\n段落\n\nSecond one\nis here\n\n\n\nThird\n";
my $tab   = "a\tbc\tdef\n\tx\n";
my $long  = join '', 0..9, 'A'..'Z', "\n";

my @case = (
    [ '--padding _ -w4'          => "ab\n" ],
    [ '-x 4 -w -1'               => $tab ],
    [ '-x -w10'                  => $tab ],
    [ '-x4w6'                    => $tab ],
    [ '--expand=2 --width=5'     => $tab ],
    [ '--bound word -w3'         => "abcdef\n" ],
    [ '-w 2:10:2'                => $long ],
    [ '-w 1:9:4:2'               => $long ],
    [ '-w 3:+4'                  => $long ],
    [ '-w 3,-1,3,-1,2'           => $long ],
    [ '-w80,'                    => $long ],
    [ '-w 6,-4,-1 -n'            => $long ],
    [ '-w 5 -w 3 -w -1'          => $long ],
    [ "-w '5{3}'"                => $long ],
    [ "-w '2,3{2}'"              => $long ],
    [ "-w '1:3{2}'"              => $long ],
    [ '--colrm 4 7'              => $long ],
    [ '--colrm 4'                => $long ],
    [ '--colrm 3 4 8 9'          => $long ],
    [ '--colrm'                  => $long ],
    [ '-c 3-5,8-'                => $long ],
    [ '-c 2'                     => $long ],
    [ '-c -4,7'                  => $long ],
    [ '-n -c 1-3,5-6'            => $long ],
    );
push @case,
    [ '-sw20'                    => $_ ], [ '-sw20 --no-trim' => $_ ], [ '-w20' => $_ ],
    [ '-s -w13 --padding'        => $_ ], [ '--boundary=space -w17' => $_ ],
    [ '--margin=2 -w16 --lb=all' => $_ ], [ '--lb=runin --runin=2 -w8' => $_ ],
    [ '--lb=RUNOUT --runlen=6 -w14' => $_ ], [ '--padding=_ -w10,10' => $_ ],
    [ '--ambiguous=wide -w6'     => $_ ], [ '--discard=EL -w15' => $_ ],
    [ "--splitwide '--lefthalf=<' '--righthalf=>' -w7" => $_ ], [ "'--splitwide=<>' -w7" => $_ ],
    [ "'--splitwide=:' -w7"      => $_ ], [ "--prefix '> ' -w12 -p" => $_ ],
    for $ja, $en, $color;
push @case,
    [ '-r -sw20'                 => $para ],
    [ '-r'                       => $para ],
    [ '-r --padding -w20'        => $para ],
    [ '-p -p -w10'               => $para ],
    [ '-ppw10'                   => $para ],
    [ '--crmode -w80'            => "a b\rc\r\nd\r日本\r語\n" ],
    [ '--crmode -w4'             => "abcdef\rghi\n" ],
    [ '--tabstyle=shade -x -w20' => $tab ],
    [ '--tabstyle=dot,space -x -w20' => $tab ],
    [ '--tabhead=▒ --tabspace=░ -x -w20' => $tab ],
    [ "--separate '\\t' -w5"     => $long ],
    [ '--separate :: -w5'        => $long ],
    [ '-w5'                      => "abcdefgh\r\nxyz\r\n" ],
    [ '-w4 --trim'               => "aaaa bbbb        cccc\n" ],
    [ '-w4 --trim --padding'     => "aaaa bbbb        cccc\n" ],
    [ '-w 1,0,2,0,3,9'           => $long ],
    [ '-w 3,-3,0'                => $long ],
    [ '-w -3,0'                  => $long ],
    [ '-w 40,5,-1 --padding=_'   => $long ],
    [ '-w5'                      => "abc\fdefghij\n\n\nk\x0blm" ],
    [ '-w10 --padding'           => "\n\nab\n\n" ],
    [ '-w5 -n --padding'         => $long ],
    [ '-w5 --smart --no-smart'   => $en ],
    [ '-w= '                     => 'x' x 30 ],
    [ "--autoindent '^\\w+: ' -w20 -s" => "note: $en" ],
    [ "--autoindent '^\\w+: ' --indentchar=. -w20 -s" => "note: $en" ],
    [ "--autoindent '^.{30}' -w20 -s" => "note: $en" ],
    [ "--autoindent '^\\w+: ' -w-1" => "note: $en" ],
    [ "--autoindent '\\w+: (?=The)' -w20 -s" => "note: $en" ],
    [ "--autoindent '(?i)^NOTE:\\h' -w20 -s" => "note: $en" ],
    [ "--autoindent '[\\h>]+' -w20 -s --keepindent" => " > $en" ],
    [ "--autoindent '(?<q>>\\h*)([-*] )?' --keepindent=named -w20 -s" => "> - $en" ],
    [ "--autoindent '(>\\h*)([-*] )?' --keepindent=group --no-keepindent -w20 -s" => "> - $en" ],
    [ "--autoindent '^\\s*' -w12" => "\tabcdefghijkl\n" ],
    [ "--prefix '\e[38;2;100;100;100m|\e[m ' -sw20" => $ja ],
    [ "--prefix '\e[32m│\e[m ' -w10" => $ja ],
    [ "--prefix '\e[32m> ' -w10 --padding" => $ja ],
    [ "--autoindent '[[:space:]]*' -w12" => "\x{3000}\x{3000}$ja" ],
    [ "--autoindent '\\H*\\h' -w20"   => $ja ],
    [ "--prefix '\t' -x -w8"     => $long ],
    [ '-w1 --splitwide=漢字'     => $ja ],
    [ '-w0'                      => $long ],
    [ '-w abc'                   => $long ],
    [ '--margin=5 -w5'           => $long ],
    [ '--runin=x'                => $long ],
    [ '--tabstyle=nothing'       => $long ],
    [ '--keepindent=foo --autoindent=T' => $en ],
    ;
record('case', [ shellwords $_->[0] ], $_->[1]) for @case;
