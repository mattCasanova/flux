#!/usr/bin/perl
# Runs a command that prints to the terminal this runs in, and says
# how long the terminal took to read all it printed, in milliseconds,
# and after that how long the command took to hand it over, and when
# it began, in seconds since 1970, all on one line.
#
# The time ends when the terminal answers a question put after the
# command's last byte: where its cursor is. A terminal answers only once
# it has read everything before the question, so one that takes the
# bytes fast and reads them later is timed for the reading too. Timed
# to the writer's last write, it would look as fast as it took them.
#
# The answer is checked as well: the cursor is on the terminal's last
# row, after the few characters written under what was printed. That
# says the end of it came and was read in its place. It does not say
# that no byte before it was lost: nothing a terminal can be asked
# says that.
#
# perf-timed.pl COMMAND [ARGUMENT...]
use strict;
use warnings;
use IO::Select;
use Time::HiRes qw(time);

my $answer_seconds = 60;
my $tail = 'the end';

@ARGV or die "perf-timed: name the command that prints\n";
open my $tty, '+<', '/dev/tty' or die "perf-timed: no terminal: $!\n";

# The answer comes as if typed: it is not to be shown, and is to be
# read as it comes and not at the end of a line.
my $was = `stty -g </dev/tty`;
chomp $was;
$was ne '' or die "perf-timed: the terminal's settings could not be read\n";
END { system "stty '$was' </dev/tty" if defined $was && $was ne '' }
system('stty -echo -icanon min 1 time 0 </dev/tty') == 0
    or die "perf-timed: the terminal's settings could not be changed\n";
my ($rows) = `stty size </dev/tty` =~ /^(\d+) /
    or die "perf-timed: the terminal does not say how many rows it has\n";

my $began = time;
my $prints = fork // die "perf-timed: $ARGV[0] could not be started: $!\n";
if (!$prints) {
    open STDOUT, '>&', $tty or die "perf-timed: $!\n";
    exec { $ARGV[0] } @ARGV or die "perf-timed: $ARGV[0]: $!\n";
}
waitpid $prints, 0;
$? == 0 or die "perf-timed: `@ARGV` failed\n";
my $written = (time - $began) * 1000;
syswrite $tty, "\r\n$tail\e[6n";

my $answer = '';
my $waits = IO::Select->new($tty);
my $until = time + $answer_seconds;
until ($answer =~ /\e\[(\d+);(\d+)R/) {
    $waits->can_read($until - time)
        or die "perf-timed: the terminal did not say where its cursor is in $answer_seconds seconds\n";
    sysread $tty, $answer, 64, length $answer
        or die "perf-timed: the terminal's answer could not be read\n";
}
my $took = (time - $began) * 1000;
my ($row, $column) = $answer =~ /\e\[(\d+);(\d+)R/;
$row == $rows && $column == length($tail) + 1
    or die "perf-timed: the cursor ended at row $row, column $column, and not at row $rows, column "
    . (length($tail) + 1) . ": the end of what `@ARGV` printed was not read in its place\n";
printf "%.0f %.0f %.6f\n", $took, $written, $began;
